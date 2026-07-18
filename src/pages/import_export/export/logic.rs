use crate::dialog::state::DialogData;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::pages::import_export::common::csv::write_csv_record;
use crate::pages::import_export::common::schema::exportable_columns;
use crate::pages::import_export::export::data::{ExportData, ExportPreview};
use crate::pages::import_export::export::state::ExportPageState;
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
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
) {
    page.sync_from_editor();
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(export_csv(&mut page.state, grpc))
    });
    match result {
        Ok(message) => {
            state.interaction.command_message = message.clone();
            if let Ok(export_path) = resolve_export_path(&page.state) {
                if let Some(parent) = export_path.parent() {
                    state.last_export_path = parent.to_string_lossy().to_string();
                }
            }
            orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                DialogData::new(
                    &crate::tr!("dialog-export-success-title"),
                    &message,
                    vec![crate::tr!("common-ok")],
                    crate::ui::handlers::context::DialogPurpose::ExportSuccess,
                ),
            ));
        }
        Err(error) => {
            page.state.status_message =
                crate::tr!("status-export-failed", "error" => format!("{}", error));
            state.interaction.command_message = page.state.status_message.clone();
            orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                DialogData::new(
                    &crate::tr!("dialog-export-failed-title"),
                    &page.state.status_message,
                    vec![crate::tr!("common-ok")],
                    crate::ui::handlers::context::DialogPurpose::ExportFailed,
                ),
            ));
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
            bail!(
                "{}",
                crate::tr!("error-export-path-missing", "path" => directory.display().to_string())
            );
        }
        Ok(directory.join(path))
    }
}

pub async fn export_csv(state: &mut ExportData, grpc: &mut GrpcClient) -> Result<String> {
    let target_tables = state.target_tables();
    if state.target_profile.trim().is_empty() || target_tables.is_empty() {
        bail!(crate::tr!("error-export-profile-table-required"));
    }

    let tables = load_export_tables(state, grpc, &target_tables).await?;
    let max_count = tables.iter().map(|table| table.count).max().unwrap_or(0);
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
    let multi_table = tables.len() > 1;
    if multi_table {
        write_csv_record(&mut writer, &table_header_row(&tables))?;
    }
    write_csv_record(&mut writer, &column_header_row(&tables))?;
    for position in 1..=max_count {
        let position = i32::try_from(position)
            .with_context(|| format!("Row position {} exceeds supported range", position))?;
        let mut values = Vec::new();
        for table in &tables {
            if position as u64 > table.count {
                values.extend(std::iter::repeat_n(String::new(), table.columns.len()));
                continue;
            }
            let response = grpc
                .get_table_data_by_position(
                    state.target_profile.clone(),
                    table.name.clone(),
                    position,
                )
                .await
                .with_context(|| {
                    format!(
                        "Failed to fetch row at position {} from table '{}'",
                        position, table.name
                    )
                })?;
            values.extend(
                table
                    .columns
                    .iter()
                    .map(|column| response.data.get(column).cloned().unwrap_or_default()),
            );
        }
        write_csv_record(&mut writer, &values)?;
    }
    writer.flush()?;

    let message = if multi_table {
        format!(
            "Exported {} data row(s) from {} table(s) to {}",
            max_count,
            tables.len(),
            export_path.display()
        )
    } else {
        format!("Exported {} row(s) to {}", max_count, export_path.display())
    };
    state.status_message = message.clone();
    Ok(message)
}

pub async fn load_export_preview(state: &mut ExportData, grpc: &mut GrpcClient) -> Result<String> {
    let target_tables = state.target_tables();
    if state.target_profile.trim().is_empty() || target_tables.is_empty() {
        bail!(crate::tr!("error-export-preview-profile-table-required"));
    }

    let tables = load_export_tables(state, grpc, &target_tables).await?;
    let max_count = tables.iter().map(|table| table.count).max().unwrap_or(0);

    let mut rows = Vec::new();
    for position in 1..=max_count.min(PREVIEW_ROW_LIMIT) {
        let mut row = Vec::new();
        for table in &tables {
            if position > table.count {
                row.extend(std::iter::repeat_n(String::new(), table.columns.len()));
                continue;
            }
            let response = grpc
                .get_table_data_by_position(
                    state.target_profile.clone(),
                    table.name.clone(),
                    position as i32,
                )
                .await
                .with_context(|| {
                    format!(
                        "Failed to fetch row at position {} from table '{}'",
                        position, table.name
                    )
                })?;
            row.extend(
                table
                    .columns
                    .iter()
                    .map(|column| response.data.get(column).cloned().unwrap_or_default()),
            );
        }
        rows.push(row);
    }

    state.preview = ExportPreview {
        table_headers: if tables.len() > 1 {
            table_header_row(&tables)
        } else {
            Vec::new()
        },
        columns: column_header_row(&tables),
        rows,
        total_rows: max_count,
    };
    let message = format!(
        "Loaded export preview: {} of {} row(s)",
        state.preview.rows.len(),
        state.preview.total_rows
    );
    state.status_message = message.clone();
    Ok(message)
}

#[derive(Debug)]
struct ExportTable {
    name: String,
    columns: Vec<String>,
    count: u64,
}

impl ExportData {
    fn target_tables(&self) -> Vec<String> {
        if self.target_tables.is_empty() {
            crate::pages::import_export::export::data::parse_target_tables(&self.target_table)
        } else {
            self.target_tables.clone()
        }
    }
}

async fn load_export_tables(
    state: &ExportData,
    grpc: &mut GrpcClient,
    target_tables: &[String],
) -> Result<Vec<ExportTable>> {
    let mut tables = Vec::new();
    for table_name in target_tables {
        let schema = grpc
            .get_table_structure(state.target_profile.clone(), table_name.clone())
            .await
            .with_context(|| format!("Failed to load structure for table '{}'", table_name))?;
        let columns = exportable_columns(&schema);
        let count = grpc
            .get_table_data_count(state.target_profile.clone(), table_name.clone())
            .await
            .with_context(|| format!("Failed to load row count for table '{}'", table_name))?;
        if count > MAX_EXPORT_POSITION {
            bail!(
                "Cannot export {} rows from table '{}' because row positions are limited to {}",
                count,
                table_name,
                MAX_EXPORT_POSITION
            );
        }

        tables.push(ExportTable {
            name: table_name.clone(),
            columns,
            count,
        });
    }
    Ok(tables)
}

fn table_header_row(tables: &[ExportTable]) -> Vec<String> {
    tables
        .iter()
        .flat_map(|table| std::iter::repeat_n(table.name.clone(), table.columns.len()))
        .collect()
}

fn column_header_row(tables: &[ExportTable]) -> Vec<String> {
    tables
        .iter()
        .flat_map(|table| table.columns.clone())
        .collect()
}
