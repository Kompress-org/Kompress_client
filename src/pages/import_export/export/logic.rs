use crate::pages::import_export::common::csv::write_csv_record;
use crate::pages::import_export::common::schema::exportable_columns;
use crate::pages::import_export::export::data::ExportData;
use crate::pages::import_export::export::state::ExportPageState;
use crate::dialog::state::DialogData;
use crate::focus_manager::FocusIntent;
use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

const MAX_EXPORT_POSITION: u64 = i32::MAX as u64;
const PREVIEW_ROW_LIMIT: u64 = 20;

pub fn handle_export_csv_action(
    page: &mut ExportPageState,
    state: &mut AppState,
    orchestrator: &mut InputOrchestrator<'_>,
    grpc: &mut GrpcClient,
) {
    page.sync_from_editor();
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(export_csv(&mut page.state, grpc))
    });
    match result {
        Ok(message) => {
            state.interaction.command_message = message;
        }
        Err(error) => {
            page.state.status_message = format!("Export failed: {}", error);
            state.interaction.command_message = page.state.status_message.clone();
            orchestrator.apply_focus_intent(FocusIntent::ShowDialog(DialogData::new(
                "Export failed",
                &page.state.status_message,
                vec!["OK".to_string()],
                crate::ui::handlers::context::DialogPurpose::ExportFailed,
            )));
        }
    }
    page.sync_editor_from_state();
}

fn resolve_export_path(state: &ExportData) -> Result<PathBuf> {
    let filename = state.export_filename();
    let path = PathBuf::from(&filename);
    if path.is_absolute() {
        return Ok(path);
    }

    let export_directory = state.export_directory.trim();
    if export_directory.is_empty() {
        Ok(dirs::download_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("komp_ac_exports")
            .join(path))
    } else {
        let directory = PathBuf::from(export_directory);
        if !directory.is_dir() {
            bail!("Export path '{}' does not exist", directory.display());
        }
        Ok(directory.join(path))
    }
}

pub async fn export_csv(state: &mut ExportData, grpc: &mut GrpcClient) -> Result<String> {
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
    let export_path = resolve_export_path(state)?;

    if state.export_directory.trim().is_empty() {
        if let Some(parent) = export_path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create export directory '{}'", parent.display())
            })?;
        }
    }

    let file = File::create(&export_path)
        .with_context(|| format!("Failed to create export file '{}'", export_path.display()))?;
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

    let message = format!("Exported {} row(s) to {}", count, export_path.display());
    state.status_message = message.clone();
    Ok(message)
}

pub async fn load_export_preview(state: &mut ExportData, grpc: &mut GrpcClient) -> Result<String> {
    if state.target_profile.trim().is_empty() || state.target_table.trim().is_empty() {
        bail!("Target profile and table are required for export preview");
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

    let mut rows = Vec::new();
    for position in 1..=count.min(PREVIEW_ROW_LIMIT) {
        let response = grpc
            .get_table_data_by_position(
                state.target_profile.clone(),
                state.target_table.clone(),
                position as i32,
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

    state.preview = crate::pages::import_export::export::data::ExportPreview {
        columns,
        rows,
        total_rows: count,
    };
    let message = format!(
        "Loaded export preview: {} of {} row(s)",
        state.preview.rows.len(),
        state.preview.total_rows
    );
    state.status_message = message.clone();
    Ok(message)
}
