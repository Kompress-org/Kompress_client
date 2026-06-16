use crate::pages::import_export::common::csv::CsvRecordReader;
use crate::pages::import_export::common::schema::{
    column_type_map, csv_value_to_proto, importable_columns,
};
use crate::pages::import_export::import::data::{CsvPreview, ImportData, ImportProgress};
use crate::pages::import_export::import::state::ImportPageState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Context, Result, anyhow, bail};
use common::proto::komp_ac::tables_data::{PostTableDataBulkRequest, PostTableDataBulkRow};
use prost_types::Value;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

const PREVIEW_ROW_LIMIT: usize = 10;

pub fn handle_preview_csv_action(
    page: &mut ImportPageState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
) {
    page.sync_from_editor();
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(preview_csv(&mut page.state, grpc))
    });
    match result {
        Ok(message) => state.interaction.command_message = message,
        Err(error) => {
            page.state.status_message = format!("Preview failed: {}", error);
            state.interaction.command_message = page.state.status_message.clone();
        }
    }
    page.sync_editor_from_state();
}

pub fn handle_import_csv_action(
    page: &mut ImportPageState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
) {
    page.sync_from_editor();
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(import_csv(&mut page.state, grpc))
    });
    match result {
        Ok(message) => state.interaction.command_message = message,
        Err(error) => {
            page.state.status_message = format!("Import failed: {}", error);
            state.interaction.command_message = page.state.status_message.clone();
        }
    }
    page.sync_editor_from_state();
}

pub async fn preview_csv(state: &mut ImportData, grpc: &mut GrpcClient) -> Result<String> {
    validate_required_inputs(state)?;
    let schema = grpc
        .get_table_structure(state.target_profile.clone(), state.target_table.clone())
        .await
        .context("Failed to load target table structure")?;
    let target_columns = importable_columns(&schema);
    let field_mapping = parse_field_mapping(&state.field_mapping)?;

    let file = File::open(state.csv_path.trim())
        .with_context(|| format!("Failed to open CSV '{}'", state.csv_path.trim()))?;
    let mut reader = CsvRecordReader::new(BufReader::new(file));
    let headers = reader
        .next_record()?
        .ok_or_else(|| anyhow!("CSV file is empty"))?;
    let mapped_headers = map_headers(&headers, &field_mapping);

    let missing_targets: Vec<_> = mapped_headers
        .iter()
        .filter(|header| !target_columns.contains(*header))
        .cloned()
        .collect();
    if !missing_targets.is_empty() {
        bail!(
            "Mapped columns are not in target table '{}': {}",
            state.target_table,
            missing_targets.join(", ")
        );
    }

    let mut rows = Vec::new();
    while rows.len() < PREVIEW_ROW_LIMIT {
        let Some(row) = reader.next_record()? else {
            break;
        };
        rows.push(row);
    }

    state.preview = CsvPreview {
        headers,
        mapped_headers,
        total_preview_rows: rows.len(),
        rows,
    };
    let message = format!(
        "Preview loaded: {} row(s), {} mapped column(s)",
        state.preview.total_preview_rows,
        state.preview.mapped_headers.len()
    );
    state.status_message = message.clone();
    Ok(message)
}

pub async fn import_csv(state: &mut ImportData, grpc: &mut GrpcClient) -> Result<String> {
    validate_required_inputs(state)?;
    let chunk_size = state.parsed_chunk_size().map_err(|error| anyhow!(error))?;
    let schema = grpc
        .get_table_structure(state.target_profile.clone(), state.target_table.clone())
        .await
        .context("Failed to load target table structure")?;
    let type_map = column_type_map(&schema);
    let target_columns = importable_columns(&schema);
    let field_mapping = parse_field_mapping(&state.field_mapping)?;

    let mut progress = load_progress().unwrap_or_default();
    if progress.source_table != state.source_table
        || progress.target_profile != state.target_profile
        || progress.target_table != state.target_table
    {
        progress = ImportProgress {
            source_table: state.source_table.clone(),
            target_profile: state.target_profile.clone(),
            target_table: state.target_table.clone(),
            ..ImportProgress::default()
        };
    }

    let file = File::open(state.csv_path.trim())
        .with_context(|| format!("Failed to open CSV '{}'", state.csv_path.trim()))?;
    let mut reader = CsvRecordReader::new(BufReader::new(file));
    let headers = reader
        .next_record()?
        .ok_or_else(|| anyhow!("CSV file is empty"))?;
    let mapped_headers = map_headers(&headers, &field_mapping);
    let unknown_targets: Vec<_> = mapped_headers
        .iter()
        .filter(|header| !target_columns.contains(*header))
        .cloned()
        .collect();
    if !unknown_targets.is_empty() {
        bail!(
            "Mapped columns are not in target table '{}': {}",
            state.target_table,
            unknown_targets.join(", ")
        );
    }

    for _ in 0..progress.rows_imported {
        if reader.next_record()?.is_none() {
            state.progress = progress.clone();
            state.status_message = "Import is already complete for stored progress.".to_string();
            return Ok(state.status_message.clone());
        }
    }

    let mut chunk = Vec::with_capacity(chunk_size);
    let mut chunk_source_ids = Vec::with_capacity(chunk_size);
    while let Some(row) = reader.next_record()? {
        let data = row_to_data_map(&mapped_headers, &row, &type_map)?;
        chunk_source_ids.push(source_primary_key(&headers, &row).unwrap_or_default());
        chunk.push(PostTableDataBulkRow { data });

        if chunk.len() >= chunk_size {
            send_chunk(
                state,
                grpc,
                &mut progress,
                std::mem::take(&mut chunk),
                std::mem::take(&mut chunk_source_ids),
            )
            .await?;
        }
    }

    if !chunk.is_empty() {
        send_chunk(
            state,
            grpc,
            &mut progress,
            std::mem::take(&mut chunk),
            std::mem::take(&mut chunk_source_ids),
        )
        .await?;
    }

    progress.last_error.clear();
    state.progress = progress.clone();
    save_progress(&progress)?;
    let message = format!(
        "Import complete: {} row(s), {} inserted id(s)",
        progress.rows_imported, progress.inserted_ids_count
    );
    state.status_message = message.clone();
    Ok(message)
}

async fn send_chunk(
    state: &mut ImportData,
    grpc: &mut GrpcClient,
    progress: &mut ImportProgress,
    rows: Vec<PostTableDataBulkRow>,
    source_ids: Vec<String>,
) -> Result<()> {
    let row_count = rows.len();
    let request = PostTableDataBulkRequest {
        profile_name: state.target_profile.clone(),
        table_name: state.target_table.clone(),
        rows,
    };

    match grpc.post_table_data_bulk(request).await {
        Ok(response) => {
            progress.rows_imported += response.responses.len();
            progress.inserted_ids_count += response
                .responses
                .iter()
                .filter(|row| row.inserted_id > 0)
                .count();
            if let Some(last_source_id) = source_ids
                .iter()
                .take(response.responses.len())
                .rev()
                .find(|source_id| !source_id.is_empty())
            {
                progress.last_source_primary_key = last_source_id.clone();
            }
            progress.last_error.clear();
            state.progress = progress.clone();
            state.status_message = format!(
                "Imported {} row(s). Last chunk: {} row(s).",
                progress.rows_imported, row_count
            );
            save_progress(progress)?;
            Ok(())
        }
        Err(error) => {
            let message = error.to_string();
            let inserted = parse_inserted_prefix_count(&message).unwrap_or(0);
            progress.rows_imported += inserted;
            progress.inserted_ids_count += inserted;
            if let Some(last_source_id) = source_ids
                .iter()
                .take(inserted)
                .rev()
                .find(|source_id| !source_id.is_empty())
            {
                progress.last_source_primary_key = last_source_id.clone();
            }
            progress.last_error = message.clone();
            state.progress = progress.clone();
            state.status_message = format!(
                "Import stopped after {} row(s): {}",
                progress.rows_imported, message
            );
            save_progress(progress)?;
            Err(anyhow!(state.status_message.clone()))
        }
    }
}

fn validate_required_inputs(state: &ImportData) -> Result<()> {
    if state.csv_path.trim().is_empty() {
        bail!("CSV path is required");
    }
    if state.source_table.trim().is_empty() {
        bail!("Source table is required");
    }
    if state.target_profile.trim().is_empty() {
        bail!("Target profile is required");
    }
    if state.target_table.trim().is_empty() {
        bail!("Target table is required");
    }
    Ok(())
}

fn parse_field_mapping(input: &str) -> Result<HashMap<String, String>> {
    let mut mapping = HashMap::new();
    for part in input.split([',', ';']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((source, target)) = part.split_once('=') else {
            bail!("Invalid field map '{}'. Use old=current pairs.", part);
        };
        let source = source.trim();
        let target = target.trim();
        if source.is_empty() || target.is_empty() {
            bail!(
                "Invalid field map '{}'. Source and target are required.",
                part
            );
        }
        mapping.insert(source.to_string(), target.to_string());
    }
    Ok(mapping)
}

fn map_headers(headers: &[String], mapping: &HashMap<String, String>) -> Vec<String> {
    headers
        .iter()
        .map(|header| {
            mapping
                .get(header)
                .cloned()
                .unwrap_or_else(|| header.clone())
        })
        .collect()
}

fn row_to_data_map(
    mapped_headers: &[String],
    row: &[String],
    type_map: &HashMap<String, String>,
) -> Result<HashMap<String, Value>> {
    let mut data = HashMap::new();
    for (index, target_column) in mapped_headers.iter().enumerate() {
        let Some(data_type) = type_map.get(target_column) else {
            continue;
        };
        let raw = row.get(index).map(|value| value.trim()).unwrap_or("");
        data.insert(target_column.clone(), csv_value_to_proto(raw, data_type)?);
    }
    Ok(data)
}

fn source_primary_key(headers: &[String], row: &[String]) -> Option<String> {
    headers
        .iter()
        .position(|header| header == "id")
        .and_then(|index| row.get(index))
        .filter(|value| !value.is_empty())
        .cloned()
}

fn parse_inserted_prefix_count(message: &str) -> Option<usize> {
    let (_, rest) = message.split_once("after inserting ")?;
    let (count, _) = rest.split_once(" rows")?;
    count.trim().parse().ok()
}

fn progress_path() -> PathBuf {
    let mut dir = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    dir.push("komp_ac");
    dir.push("imports");
    dir.push("progress.json");
    dir
}

fn load_progress() -> Result<ImportProgress> {
    let path = progress_path();
    let content = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&content)?)
}

fn save_progress(progress: &ImportProgress) -> Result<()> {
    let path = progress_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(progress)?;
    std::fs::write(path, content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bulk_insert_prefix_count() {
        let message = "Bulk insert failed at row 217 after inserting 217 rows: bad";
        assert_eq!(parse_inserted_prefix_count(message), Some(217));
    }
}
