use crate::pages::import_export::common::csv::write_csv_record;
use crate::pages::import_export::common::schema::exportable_columns;
use crate::pages::import_export::export::data::{ExportData, ExportPreview};
use crate::services::grpc_client::GrpcClient;
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::io::{BufWriter, Write};

const MAX_EXPORT_POSITION: u64 = i32::MAX as u64;

/// Loads the columns and a capped sample of rows for the Export page preview.
pub async fn load_export_preview(state: &ExportData, grpc: &mut GrpcClient) -> Result<ExportPreview> {
    if state.target_profile.trim().is_empty() || state.target_table.trim().is_empty() {
        bail!("Target profile and table are required to preview the export");
    }

    let schema = grpc
        .get_table_structure(state.target_profile.clone(), state.target_table.clone())
        .await
        .context("Failed to load target table structure")?;
    let columns = exportable_columns(&schema);
    let total_rows = grpc
        .get_table_data_count(state.target_profile.clone(), state.target_table.clone())
        .await
        .context("Failed to load table row count")?;

    let sample = total_rows.min(ExportPreview::MAX_ROWS as u64);
    let mut rows = Vec::with_capacity(sample as usize);
    for position in 1..=sample {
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
        rows.push(
            columns
                .iter()
                .map(|column| response.data.get(column).cloned().unwrap_or_default())
                .collect(),
        );
    }

    Ok(ExportPreview {
        loaded: true,
        columns,
        rows,
        total_rows,
        error: None,
    })
}

pub async fn export_csv(state: &mut ExportData, grpc: &mut GrpcClient) -> Result<String> {
    use crate::utils::debug_logger::export_log;

    export_log(&format!(
        "export_csv: start profile='{}' table='{}' path='{}'",
        state.target_profile, state.target_table, state.export_path
    ));
    if state.target_profile.trim().is_empty() || state.target_table.trim().is_empty() {
        bail!("Target profile and table are required for export");
    }

    let schema = grpc
        .get_table_structure(state.target_profile.clone(), state.target_table.clone())
        .await
        .context("Failed to load target table structure")?;
    let columns = exportable_columns(&schema);
    export_log(&format!("export_csv: structure ok, {} column(s): {:?}", columns.len(), columns));
    let count = grpc
        .get_table_data_count(state.target_profile.clone(), state.target_table.clone())
        .await
        .context("Failed to load table row count")?;
    export_log(&format!("export_csv: row count = {}", count));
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

    export_log(&format!("export_csv: creating file '{}'", export_path));
    let file = File::create(&export_path)
        .with_context(|| format!("Failed to create export file '{}'", export_path))?;
    let mut writer = BufWriter::new(file);
    write_csv_record(&mut writer, &columns)?;
    for position in 1..=count {
        let position = i32::try_from(position)
            .with_context(|| format!("Row position {} exceeds supported range", position))?;
        export_log(&format!("export_csv: fetching row {}", position));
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
    export_log(&format!("export_csv: done — {}", message));
    state.status_message = message.clone();
    Ok(message)
}
