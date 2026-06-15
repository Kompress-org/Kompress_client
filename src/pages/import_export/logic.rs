use crate::pages::import_export::data::{CsvPreview, ImportExportState, ImportProgress};
use crate::services::grpc_client::GrpcClient;
use anyhow::{anyhow, bail, Context, Result};
use common::proto::komp_ac::table_structure::TableStructureResponse;
use common::proto::komp_ac::tables_data::{
    PostTableDataBulkRequest, PostTableDataBulkRow,
};
use prost_types::{value::Kind, NullValue, Value};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;

const PREVIEW_ROW_LIMIT: usize = 10;
const MAX_EXPORT_POSITION: u64 = i32::MAX as u64;

pub async fn preview_csv(state: &mut ImportExportState, grpc: &mut GrpcClient) -> Result<String> {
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
    let headers = reader.next_record()?.ok_or_else(|| anyhow!("CSV file is empty"))?;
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

pub async fn import_csv(state: &mut ImportExportState, grpc: &mut GrpcClient) -> Result<String> {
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
    let headers = reader.next_record()?.ok_or_else(|| anyhow!("CSV file is empty"))?;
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

pub async fn export_csv(state: &mut ImportExportState, grpc: &mut GrpcClient) -> Result<String> {
    if state.target_profile.trim().is_empty() || state.target_table.trim().is_empty() {
        bail!("Target profile and table are required for export");
    }

    let schema = grpc
        .get_table_structure(state.target_profile.clone(), state.target_table.clone())
        .await
        .context("Failed to load target table structure")?;
    let columns = exportable_columns(&schema);
    let count = grpc
        .get_table_data_count(state.target_profile.clone(), state.target_table.clone())
        .await
        .context("Failed to load table row count")?;
    if count > MAX_EXPORT_POSITION {
        bail!(
            "Cannot export {} rows because row positions are limited to {}",
            count,
            MAX_EXPORT_POSITION
        );
    }
    let export_path = if state.export_path.trim().is_empty() {
        state.default_export_path()
    } else {
        state.export_path.trim().to_string()
    };

    let file = File::create(&export_path)
        .with_context(|| format!("Failed to create export file '{}'", export_path))?;
    let mut writer = BufWriter::new(file);
    write_csv_record(&mut writer, &columns)?;
    for position in 1..=count {
        let position = i32::try_from(position)
            .with_context(|| format!("Row position {} exceeds supported range", position))?;
        let response = grpc
            .get_table_data_by_position(
                state.target_profile.clone(),
                state.target_table.clone(),
                position,
            )
            .await
            .with_context(|| format!("Failed to fetch row at position {}", position))?;
        let values = columns
            .iter()
            .map(|column| response.data.get(column).cloned().unwrap_or_default())
            .collect::<Vec<_>>();
        write_csv_record(&mut writer, &values)?;
    }
    writer.flush()?;

    let message = format!("Exported {} row(s) to {}", count, export_path);
    state.status_message = message.clone();
    Ok(message)
}

async fn send_chunk(
    state: &mut ImportExportState,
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

fn validate_required_inputs(state: &ImportExportState) -> Result<()> {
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
            bail!("Invalid field map '{}'. Source and target are required.", part);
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

fn csv_value_to_proto(raw: &str, data_type: &str) -> Result<Value> {
    if raw.is_empty() {
        return Ok(Value {
            kind: Some(Kind::NullValue(NullValue::NullValue as i32)),
        });
    }

    let normalized = data_type.to_ascii_uppercase();
    let kind = if normalized == "BOOLEAN" || normalized == "BOOL" {
        match raw.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" | "yes" | "y" => Kind::BoolValue(true),
            "false" | "f" | "0" | "no" | "n" => Kind::BoolValue(false),
            _ => bail!("Invalid boolean value '{}'", raw),
        }
    } else if matches!(
        normalized.as_str(),
        "INTEGER" | "INT" | "INT4" | "INT2" | "BIGINT" | "INT8"
    ) {
        let integer = raw
            .parse::<i64>()
            .with_context(|| format!("Invalid integer value '{}'", raw))?;
        Kind::NumberValue(integer as f64)
    } else if normalized.starts_with("NUMERIC") || normalized.starts_with("DECIMAL") {
        Kind::StringValue(raw.to_string())
    } else {
        Kind::StringValue(raw.to_string())
    };

    Ok(Value { kind: Some(kind) })
}

fn importable_columns(schema: &TableStructureResponse) -> HashSet<String> {
    schema
        .columns
        .iter()
        .filter(|column| {
            !column.is_primary_key && column.name != "id" && column.name != "created_at"
        })
        .map(|column| column.name.clone())
        .collect()
}

fn exportable_columns(schema: &TableStructureResponse) -> Vec<String> {
    schema
        .columns
        .iter()
        .filter(|column| {
            !column.is_primary_key
                && column.name != "id"
                && column.name != "deleted"
                && column.name != "created_at"
        })
        .map(|column| column.name.clone())
        .collect()
}

fn column_type_map(schema: &TableStructureResponse) -> HashMap<String, String> {
    schema
        .columns
        .iter()
        .map(|column| (column.name.clone(), column.data_type.clone()))
        .collect()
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

struct CsvRecordReader<R> {
    reader: R,
    buffer: String,
}

impl<R: BufRead> CsvRecordReader<R> {
    fn new(reader: R) -> Self {
        Self {
            reader,
            buffer: String::new(),
        }
    }

    fn next_record(&mut self) -> Result<Option<Vec<String>>> {
        self.buffer.clear();
        let mut line = String::new();
        loop {
            line.clear();
            let bytes = self.reader.read_line(&mut line)?;
            if bytes == 0 {
                if self.buffer.is_empty() {
                    return Ok(None);
                }
                break;
            }
            self.buffer.push_str(&line);
            if csv_record_complete(&self.buffer) {
                break;
            }
        }
        Ok(Some(parse_csv_record(self.buffer.trim_end_matches(['\r', '\n']))?))
    }
}

fn csv_record_complete(record: &str) -> bool {
    let mut in_quotes = false;
    let mut chars = record.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                let _ = chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        }
    }
    !in_quotes
}

fn parse_csv_record(record: &str) -> Result<Vec<String>> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = record.chars().peekable();
    let mut in_quotes = false;

    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                current.push('"');
                let _ = chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(current);
                current = String::new();
            }
            _ => current.push(ch),
        }
    }

    if in_quotes {
        bail!("CSV record has an unterminated quoted field");
    }
    fields.push(current);
    Ok(fields)
}

fn write_csv_record(writer: &mut impl Write, fields: &[String]) -> Result<()> {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            writer.write_all(b",")?;
        }
        let needs_quotes = field.contains([',', '"', '\n', '\r']);
        if needs_quotes {
            writer.write_all(b"\"")?;
            writer.write_all(field.replace('"', "\"\"").as_bytes())?;
            writer.write_all(b"\"")?;
        } else {
            writer.write_all(field.as_bytes())?;
        }
    }
    writer.write_all(b"\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_csv_fields() {
        let row = parse_csv_record(r#"name,"hello, ""world""",42"#).unwrap();
        assert_eq!(row, vec!["name", "hello, \"world\"", "42"]);
    }

    #[test]
    fn parses_bulk_insert_prefix_count() {
        let message = "Bulk insert failed at row 217 after inserting 217 rows: bad";
        assert_eq!(parse_inserted_prefix_count(message), Some(217));
    }
}
