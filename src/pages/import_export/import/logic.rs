use crate::pages::import_export::common::csv::{CsvRecordReader, write_csv_record};
use crate::pages::import_export::common::schema::{
    column_type_map, csv_value_to_proto, exportable_columns,
};
use crate::pages::import_export::import::data::{CsvPreview, ImportData, ImportProgress};
use crate::pages::import_export::import::state::ImportPageState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Context, Result, anyhow, bail};
use common::proto::komp_ac::tables_data::{PostTableDataBulkRequest, PostTableDataBulkRow};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

const IMPORT_CHUNK_SIZE: usize = 1_000;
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

pub fn handle_export_head_action(
    page: &mut ImportPageState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
) {
    page.sync_from_editor();
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(export_import_head(&mut page.state, grpc))
    });
    match result {
        Ok(message) => state.interaction.command_message = message,
        Err(error) => {
            page.state.status_message = format!("Export head failed: {}", error);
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

pub async fn export_import_head(state: &mut ImportData, grpc: &mut GrpcClient) -> Result<String> {
    validate_required_inputs(state)?;
    let target_tables = state.target_tables();
    let tables = load_import_tables(state, grpc, &target_tables).await?;
    let export_path = resolve_export_head_path(state, &target_tables)?;
    if let Some(parent) = export_path.parent() {
        std::fs::create_dir_all(parent).with_context(|| {
            format!("Failed to create export head directory '{}'", parent.display())
        })?;
    }

    let file = File::create(&export_path).with_context(|| {
        format!(
            "Failed to create export head file '{}'",
            export_path.display()
        )
    })?;
    let mut writer = BufWriter::new(file);
    let table_headers = if tables.len() > 1 {
        table_header_row(&tables)
    } else {
        Vec::new()
    };
    let headers = column_header_row(&tables);
    if !table_headers.is_empty() {
        write_csv_record(&mut writer, &table_headers)?;
    }
    write_csv_record(&mut writer, &headers)?;
    writer.flush()?;

    state.preview = CsvPreview {
        table_headers,
        headers,
        total_preview_rows: 0,
        rows: Vec::new(),
    };
    let message = format!(
        "Exported import head for {} table(s) to {}",
        tables.len(),
        export_path.display()
    );
    state.status_message = message.clone();
    Ok(message)
}

pub async fn preview_csv(state: &mut ImportData, grpc: &mut GrpcClient) -> Result<String> {
    validate_required_inputs(state)?;
    let target_tables = state.target_tables();
    let tables = load_import_tables(state, grpc, &target_tables).await?;

    let file = File::open(state.csv_path.trim())
        .with_context(|| format!("Failed to open CSV '{}'", state.csv_path.trim()))?;
    let mut reader = CsvRecordReader::new(BufReader::new(file));
    let header = read_import_header(&mut reader, &tables)?;
    let mut rows = Vec::new();
    while rows.len() < PREVIEW_ROW_LIMIT {
        let Some(row) = reader.next_record()? else {
            break;
        };
        rows.push(row);
    }

    state.preview = CsvPreview {
        table_headers: header.table_headers,
        headers: header.columns,
        total_preview_rows: rows.len(),
        rows,
    };
    let message = format!(
        "Preview loaded: {} row(s), {} column(s)",
        state.preview.total_preview_rows,
        state.preview.headers.len()
    );
    state.status_message = message.clone();
    Ok(message)
}

pub async fn import_csv(state: &mut ImportData, grpc: &mut GrpcClient) -> Result<String> {
    validate_required_inputs(state)?;
    let target_tables = state.target_tables();
    let tables = load_import_tables(state, grpc, &target_tables).await?;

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
    let header = read_import_header(&mut reader, &tables)?;
    state.preview = CsvPreview {
        table_headers: header.table_headers.clone(),
        headers: header.columns.clone(),
        total_preview_rows: 0,
        rows: Vec::new(),
    };

    for _ in 0..progress.rows_imported {
        if reader.next_record()?.is_none() {
            state.progress = progress.clone();
            state.status_message = "Import is already complete for stored progress.".to_string();
            return Ok(state.status_message.clone());
        }
    }

    let mut chunk = Vec::with_capacity(IMPORT_CHUNK_SIZE);
    while let Some(row) = reader.next_record()? {
        chunk.push(row);

        if chunk.len() >= IMPORT_CHUNK_SIZE {
            send_data_row_chunk(
                state,
                grpc,
                &mut progress,
                &tables,
                &header,
                std::mem::take(&mut chunk),
            )
            .await?;
        }
    }

    if !chunk.is_empty() {
        send_data_row_chunk(
            state,
            grpc,
            &mut progress,
            &tables,
            &header,
            std::mem::take(&mut chunk),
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

#[derive(Debug)]
struct ImportTable {
    name: String,
    columns: Vec<String>,
    type_map: HashMap<String, String>,
}

#[derive(Debug)]
struct ImportHeader {
    table_headers: Vec<String>,
    columns: Vec<String>,
}

impl ImportData {
    fn target_tables(&self) -> Vec<String> {
        if self.target_tables.is_empty() {
            crate::pages::import_export::export::data::parse_target_tables(&self.target_table)
        } else {
            self.target_tables.clone()
        }
    }
}

async fn load_import_tables(
    state: &ImportData,
    grpc: &mut GrpcClient,
    target_tables: &[String],
) -> Result<Vec<ImportTable>> {
    if state.target_profile.trim().is_empty() || target_tables.is_empty() {
        bail!("Target profile and table are required");
    }

    let mut tables = Vec::new();
    for table_name in target_tables {
        let schema = grpc
            .get_table_structure(state.target_profile.clone(), table_name.clone())
            .await
            .with_context(|| format!("Failed to load structure for table '{}'", table_name))?;
        tables.push(ImportTable {
            name: table_name.clone(),
            columns: exportable_columns(&schema),
            type_map: column_type_map(&schema),
        });
    }
    Ok(tables)
}

fn read_import_header<R: std::io::BufRead>(
    reader: &mut CsvRecordReader<R>,
    tables: &[ImportTable],
) -> Result<ImportHeader> {
    let first = reader
        .next_record()?
        .ok_or_else(|| anyhow!("CSV file is empty"))?;

    let expected_columns = column_header_row(tables);
    if tables.len() == 1 {
        ensure_header_matches("CSV columns", &first, &expected_columns)?;
        return Ok(ImportHeader {
            table_headers: Vec::new(),
            columns: first,
        });
    }

    let expected_tables = table_header_row(tables);
    ensure_header_matches("CSV table headers", &first, &expected_tables)?;
    let columns = reader
        .next_record()?
        .ok_or_else(|| anyhow!("CSV file is missing column header row"))?;
    ensure_header_matches("CSV columns", &columns, &expected_columns)?;
    Ok(ImportHeader {
        table_headers: first,
        columns,
    })
}

fn ensure_header_matches(label: &str, actual: &[String], expected: &[String]) -> Result<()> {
    if actual == expected {
        return Ok(());
    }

    bail!(
        "{} do not match selected target tables. Expected: {}. Got: {}",
        label,
        expected.join(", "),
        actual.join(", ")
    )
}

fn table_header_row(tables: &[ImportTable]) -> Vec<String> {
    tables
        .iter()
        .flat_map(|table| std::iter::repeat_n(table.name.clone(), table.columns.len()))
        .collect()
}

fn column_header_row(tables: &[ImportTable]) -> Vec<String> {
    tables
        .iter()
        .flat_map(|table| table.columns.clone())
        .collect()
}

async fn send_data_row_chunk(
    state: &mut ImportData,
    grpc: &mut GrpcClient,
    progress: &mut ImportProgress,
    tables: &[ImportTable],
    header: &ImportHeader,
    rows: Vec<Vec<String>>,
) -> Result<()> {
    let row_count = rows.len();
    let mut inserted_ids = 0;

    for table in tables {
        let table_rows = rows
            .iter()
            .map(|row| row_to_table_data(table, header, row))
            .collect::<Result<Vec<_>>>()?;
        let response_count = send_table_chunk(state, grpc, table, table_rows).await?;
        inserted_ids += response_count;
    }

    progress.rows_imported += row_count;
    progress.inserted_ids_count += inserted_ids;
    progress.last_source_primary_key = rows
        .iter()
        .rev()
        .find_map(|row| source_primary_key(&header.columns, row))
        .unwrap_or_default();
    progress.last_error.clear();
    state.progress = progress.clone();
    state.status_message = format!(
        "Imported {} row(s). Last chunk: {} row(s).",
        progress.rows_imported, row_count
    );
    save_progress(progress)?;
    Ok(())
}

async fn send_table_chunk(
    state: &mut ImportData,
    grpc: &mut GrpcClient,
    table: &ImportTable,
    rows: Vec<PostTableDataBulkRow>,
) -> Result<usize> {
    let request = PostTableDataBulkRequest {
        profile_name: state.target_profile.clone(),
        table_name: table.name.clone(),
        rows,
    };

    match grpc.post_table_data_bulk(request).await {
        Ok(response) => Ok(response
            .responses
            .iter()
            .filter(|row| row.inserted_id > 0)
            .count()),
        Err(error) => {
            let message = error.to_string();
            state.progress.last_error = message.clone();
            state.status_message = format!(
                "Import stopped while inserting table '{}': {}",
                table.name, message
            );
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

fn resolve_export_head_path(state: &ImportData, target_tables: &[String]) -> Result<PathBuf> {
    if state.csv_path.trim().is_empty() {
        bail!("CSV path is required");
    }

    let csv_path = PathBuf::from(state.csv_path.trim());
    let slug = concise_slug(&state.target_profile, target_tables);
    let filename = if path_points_to_directory(&csv_path) {
        format!("export_head_{}.csv", slug)
    } else {
        let stem = csv_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .filter(|stem| !stem.is_empty())
            .unwrap_or("export");
        format!("{}_export_head_{}.csv", stem, slug)
    };

    let directory = if path_points_to_directory(&csv_path) {
        csv_path
    } else {
        csv_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    Ok(directory.join(filename))
}

fn path_points_to_directory(path: &Path) -> bool {
    path.is_dir()
        || path
            .to_string_lossy()
            .ends_with(std::path::MAIN_SEPARATOR)
}

fn concise_slug(profile: &str, tables: &[String]) -> String {
    let mut hasher = DefaultHasher::new();
    profile.hash(&mut hasher);
    tables.hash(&mut hasher);
    to_base36(hasher.finish() % 60_466_176)
}

fn to_base36(mut value: u64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if value == 0 {
        return "0".to_string();
    }

    let mut chars = Vec::new();
    while value > 0 {
        chars.push(DIGITS[(value % 36) as usize] as char);
        value /= 36;
    }
    chars.iter().rev().collect()
}

fn row_to_table_data(
    table: &ImportTable,
    header: &ImportHeader,
    row: &[String],
) -> Result<PostTableDataBulkRow> {
    let mut data = HashMap::new();
    for (index, target_column) in header.columns.iter().enumerate() {
        if table_name_for_column(header, index).is_some_and(|name| name != table.name) {
            continue;
        }
        if !table.columns.contains(target_column) {
            continue;
        }
        let Some(data_type) = table.type_map.get(target_column) else {
            continue;
        };
        let raw = row.get(index).map(|value| value.trim()).unwrap_or("");
        data.insert(target_column.clone(), csv_value_to_proto(raw, data_type)?);
    }
    Ok(PostTableDataBulkRow { data })
}

fn table_name_for_column(header: &ImportHeader, index: usize) -> Option<&str> {
    header
        .table_headers
        .get(index)
        .filter(|name| !name.is_empty())
        .map(String::as_str)
}

fn source_primary_key(headers: &[String], row: &[String]) -> Option<String> {
    headers
        .iter()
        .position(|header| header == "id")
        .and_then(|index| row.get(index))
        .filter(|value| !value.is_empty())
        .cloned()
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
    fn export_head_path_uses_csv_stem() {
        let mut state = ImportData::new("profile".to_string(), "table".to_string());
        state.csv_path = "/tmp/data.csv".to_string();

        let path = resolve_export_head_path(&state, &state.target_tables).unwrap();

        assert!(path.to_string_lossy().starts_with("/tmp/data_export_head_"));
        assert!(path.to_string_lossy().ends_with(".csv"));
    }

    #[test]
    fn export_head_path_uses_directory_when_csv_name_is_not_specified() {
        let mut state = ImportData::new("profile".to_string(), "table".to_string());
        state.csv_path = "/tmp/".to_string();

        let path = resolve_export_head_path(&state, &state.target_tables).unwrap();

        assert!(path.to_string_lossy().starts_with("/tmp/export_head_"));
        assert!(path.to_string_lossy().ends_with(".csv"));
    }
}
