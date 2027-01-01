use crate::config::storage::ClientPaths;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::pages::import_export::common::csv::{CsvRecordReader, csv_writer};
use crate::pages::import_export::import::data::{CsvPreview, ImportData, ImportProgress, ReviewedImport};
use crate::pages::import_export::import::state::ImportPageState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Context, Result, bail};
use common::proto::kompress::table_definition::ProfileTreeResponse;
use common::proto::kompress::tables_data::TableDataImportRow;
use kompress_app::import_export::{
    CSV_IMPORT_PREVIEW_ROW_LIMIT, ImportHeader, ImportTable, ResolvedImportTarget,
    column_header_row, load_import_tables_for_profile, profile_has_tables, profile_header_row,
    resolve_import_target_from_reader as resolve_shared_import_target, resolve_import_row_currencies, row_to_table_data,
    table_header_row,
};
use std::collections::hash_map::DefaultHasher;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use tokio::spawn;

const IMPORT_CHUNK_SIZE: usize = 10_000;

pub struct ImportResult {
    pub state: ImportData,
    pub result: Result<String>,
}

pub fn handle_preview_csv_action(
    page: &mut ImportPageState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
) {
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(preview_csv(
            page.state_mut(),
            &mut state.profile_tree,
            grpc,
        ))
    });
    match result {
        Ok(message) => state.interaction.command_message = message,
        Err(error) => {
            page.state_mut().status_message =
                crate::tr!("status-preview-failed", "error" => error.to_string());
            state.interaction.command_message = page.state().status_message.clone();
        }
    }
}

pub fn handle_export_head_action(
    page: &mut ImportPageState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
) {
    let client_paths = state.client_paths.clone();
    let output_dir = state.output_dir.clone();
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(export_import_head(
            page.state_mut(),
            &mut state.profile_tree,
            grpc,
            &client_paths,
            &output_dir,
        ))
    });
    match result {
        Ok(message) => state.interaction.command_message = message,
        Err(error) => {
            page.state_mut().status_message =
                crate::tr!("status-export-head-failed", "error" => error.to_string());
            state.interaction.command_message = page.state().status_message.clone();
        }
    }
}

pub fn handle_import_csv_action(
    page: &mut ImportPageState,
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-import-title"),
        crate::tr!("loading-processing-csv"),
    ));
    state.interaction.command_message = crate::tr!("loading-processing-csv");

    let mut import_state = page.state().clone();
    let mut profile_tree = state.profile_tree.clone();
    let mut grpc = grpc.clone();
    let sender = state.interaction.import_result_sender.clone();

    spawn(async move {
        let result = import_csv(&mut import_state, &mut profile_tree, &mut grpc).await;
        let _ = sender
            .send(ImportResult {
                state: import_state,
                result,
            })
            .await;
    });
}

pub async fn export_import_head(
    state: &mut ImportData,
    profile_tree: &mut ProfileTreeResponse,
    grpc: &mut GrpcClient,
    client_paths: &ClientPaths,
    output_dir: &Path,
) -> Result<String> {
    validate_csv_path(state)?;
    resolve_selected_target(state, profile_tree, grpc).await?;
    let target_tables = state.target_tables();
    let export_path = resolve_export_head_path(state, &target_tables, client_paths, output_dir)?;

    let file = File::create(&export_path).with_context(
        || crate::tr!("error-export-head-file", "path" => export_path.display().to_string()),
    )?;
    let mut writer = csv_writer(file);
    let tables = load_import_tables(state, grpc, &target_tables).await?;
    let table_headers = table_header_row(&tables);
    let headers = column_header_row(&tables);
    writer.write_record(profile_header_row(&state.target_profile))?;
    writer.write_record(&table_headers)?;
    writer.write_record(&headers)?;
    writer.flush()?;

    state.preview = CsvPreview {
        profile_header: profile_header_row(&state.target_profile),
        table_headers,
        headers,
        total_preview_rows: 0,
        rows: Vec::new(),
    };
    let message = format!(
        "Exported import head for profile '{}' and {} table(s) to {}",
        state.target_profile,
        tables.len(),
        export_path.display()
    );
    state.status_message = message.clone();
    Ok(message)
}

pub async fn preview_csv(
    state: &mut ImportData,
    profile_tree: &mut ProfileTreeResponse,
    grpc: &mut GrpcClient,
) -> Result<String> {
    validate_csv_path(state)?;
    let file = File::open(state.csv_path.trim())
        .with_context(|| format!("Failed to open CSV '{}'", state.csv_path.trim()))?;
    let mut reader = CsvRecordReader::new(file);
    let resolved =
        resolve_import_target_from_reader(state, profile_tree, grpc, &mut reader).await?;
    let mut rows = Vec::new();
    while rows.len() < CSV_IMPORT_PREVIEW_ROW_LIMIT {
        let Some(row) = reader.next_record()? else {
            break;
        };
        rows.push(row);
    }

    state.reviewed = Some(ReviewedImport::new(&state.csv_path, &resolved));
    state.preview = CsvPreview {
        profile_header: profile_header_row(&state.target_profile),
        table_headers: resolved.header.table_headers,
        headers: resolved.header.columns,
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

pub async fn import_csv(
    state: &mut ImportData,
    profile_tree: &mut ProfileTreeResponse,
    grpc: &mut GrpcClient,
) -> Result<String> {
    state.failed_csv_row = None;
    validate_csv_path(state)?;

    let file = File::open(state.csv_path.trim())
        .with_context(|| format!("Failed to open CSV '{}'", state.csv_path.trim()))?;
    let mut reader = CsvRecordReader::new(file);
    let resolved =
        resolve_import_target_from_reader(state, profile_tree, grpc, &mut reader).await?;
    if let Some(reviewed) = &state.reviewed {
        reviewed.ensure_current(&state.csv_path, &resolved)?;
    }
    state.preview = CsvPreview {
        profile_header: profile_header_row(&state.target_profile),
        table_headers: resolved.header.table_headers.clone(),
        headers: resolved.header.columns.clone(),
        total_preview_rows: 0,
        rows: Vec::new(),
    };

    // Atomic imports cannot resume after partially committed chunks because no chunk commits
    // independently anymore. A fresh server staging session replaces the old local checkpoint.
    let mut progress = ImportProgress {
        source_table: state.source_table.clone(),
        target_profile: state.target_profile.clone(),
        target_table: state.target_table.clone(),
        ..ImportProgress::default()
    };
    let import_id = grpc
        .begin_table_data_import(state.target_profile.clone())
        .await?
        .import_id;

    // Each batch is staged table by table; commit indexes include every table copy.
    // CSV data records are numbered from 2, after the logical header.
    let mut staged_csv_rows = Vec::new();
    let mut chunk = Vec::with_capacity(IMPORT_CHUNK_SIZE);
    loop {
        let row = match reader.next_record() {
            Ok(Some(row)) => row,
            Ok(None) => break,
            Err(error) => {
                let _ = grpc.abort_table_data_import(import_id.clone()).await;
                return Err(error);
            }
        };
        chunk.push(row);

        if chunk.len() >= IMPORT_CHUNK_SIZE {
            let result = send_data_row_chunk(
                state,
                grpc,
                &mut progress,
                &mut staged_csv_rows,
                &import_id,
                &resolved.tables,
                &resolved.header,
                std::mem::take(&mut chunk),
            )
            .await;
            if let Err(error) = result {
                let _ = grpc.abort_table_data_import(import_id.clone()).await;
                return Err(error);
            }
        }
    }

    if !chunk.is_empty() {
        let result = send_data_row_chunk(
            state,
            grpc,
            &mut progress,
            &mut staged_csv_rows,
            &import_id,
            &resolved.tables,
            &resolved.header,
            std::mem::take(&mut chunk),
        )
        .await;
        if let Err(error) = result {
            let _ = grpc.abort_table_data_import(import_id.clone()).await;
            return Err(error);
        }
    }

    let committed = match grpc.commit_table_data_import(import_id.clone()).await {
        Ok(committed) => committed,
        Err(error) => {
            state.failed_csv_row = failed_row_index(&error)
                .and_then(|index| staged_csv_rows.get(index).copied());
            let _ = grpc.abort_table_data_import(import_id).await;
            return Err(error);
        }
    };
    if !committed.success {
        let _ = grpc.abort_table_data_import(import_id).await;
        bail!(
            "This import changes inventory and requires review in the desktop application. No rows were saved."
        );
    }
    state.reviewed = None;
    progress.inserted_ids_count = usize::try_from(committed.inserted_rows).unwrap_or_default();
    progress.last_error.clear();
    state.progress = progress.clone();
    // The server has committed at this point. A local checkpoint failure must not report the
    // import itself as failed, because there is no longer anything to roll back.
    let _ = save_progress(&progress);
    let message = format!(
        "Import complete: {} row(s), {} inserted id(s)",
        progress.rows_imported, progress.inserted_ids_count
    );
    state.status_message = message.clone();
    Ok(message)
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

async fn resolve_selected_target(
    state: &mut ImportData,
    profile_tree: &mut ProfileTreeResponse,
    grpc: &mut GrpcClient,
) -> Result<()> {
    if !state.target_profile.trim().is_empty() && !state.target_tables().is_empty() {
        return Ok(());
    }

    ensure_profile_tree_loaded(profile_tree, grpc).await?;
    let profiles = candidate_profiles(profile_tree, state.target_profile.trim())?;
    let target_tables = state.target_tables();
    if target_tables.is_empty() {
        let [profile] = profiles.as_slice() else {
            bail!(crate::tr!("error-import-profile-required-head"));
        };
        let table_names = profile
            .tables
            .iter()
            .map(|table| table.name.clone())
            .collect::<Vec<_>>();
        if table_names.is_empty() {
            bail!(
                "Profile '{}' has no tables to export an import head for",
                profile.name
            );
        }
        state.target_profile = profile.name.clone();
        state.target_table = table_names.join(", ");
        state.target_tables = table_names;
        state.source_table = state.target_table.clone();
        return Ok(());
    }

    let matches = profiles
        .into_iter()
        .filter(|profile| profile_has_tables(profile, &target_tables))
        .map(|profile| profile.name.clone())
        .collect::<Vec<_>>();

    match matches.as_slice() {
        [profile_name] => {
            state.target_profile = profile_name.clone();
            state.target_table = target_tables.join(", ");
            state.target_tables = target_tables;
            state.source_table = state.target_table.clone();
            Ok(())
        }
        [] => {
            bail!(crate::tr!("error-no-profile-for-tables", "tables" => target_tables.join(", ")))
        }
        profiles => bail!(
            "Target profile is ambiguous for table(s) {}: {}",
            target_tables.join(", "),
            profiles.join(", ")
        ),
    }
}

async fn resolve_import_target_from_reader<R: std::io::Read>(
    state: &mut ImportData,
    profile_tree: &mut ProfileTreeResponse,
    grpc: &mut GrpcClient,
    reader: &mut CsvRecordReader<R>,
) -> Result<ResolvedImportTarget> {
    ensure_profile_tree_loaded(profile_tree, grpc).await?;
    let selected_tables = state.target_tables();
    let resolved = resolve_shared_import_target(
        profile_tree,
        grpc,
        state.target_profile.trim(),
        &selected_tables,
        reader,
    )
    .await?;
    state.target_profile = resolved.profile_name.clone();
    state.target_table = resolved
        .tables
        .iter()
        .map(|table| table.name.clone())
        .collect::<Vec<_>>()
        .join(", ");
    state.target_tables = resolved
        .tables
        .iter()
        .map(|table| table.name.clone())
        .collect();
    state.source_table = state.target_table.clone();
    Ok(resolved)
}

async fn load_import_tables(
    state: &ImportData,
    grpc: &mut GrpcClient,
    target_tables: &[String],
) -> Result<Vec<ImportTable>> {
    if state.target_profile.trim().is_empty() || target_tables.is_empty() {
        bail!(crate::tr!("error-import-profile-table-required"));
    }

    load_import_tables_for_profile(&state.target_profile, grpc, target_tables).await
}

async fn ensure_profile_tree_loaded(
    profile_tree: &mut ProfileTreeResponse,
    grpc: &mut GrpcClient,
) -> Result<()> {
    if profile_tree.profiles.is_empty() {
        *profile_tree = crate::table_scope::load_profile_tree(grpc).await?;
    }
    if profile_tree.profiles.is_empty() {
        bail!(crate::tr!("error-no-profiles-for-import"));
    }
    Ok(())
}

fn candidate_profiles<'a>(
    profile_tree: &'a ProfileTreeResponse,
    selected_profile: &str,
) -> Result<Vec<&'a common::proto::kompress::table_definition::profile_tree_response::Profile>> {
    if selected_profile.is_empty() {
        return Ok(profile_tree.profiles.iter().collect());
    }

    let profiles = profile_tree
        .profiles
        .iter()
        .filter(|profile| profile.name == selected_profile)
        .collect::<Vec<_>>();
    if profiles.is_empty() {
        bail!(
            crate::tr!("error-selected-profile-unavailable", "name" => format!("{}", selected_profile))
        );
    }
    Ok(profiles)
}

async fn send_data_row_chunk(
    state: &mut ImportData,
    grpc: &mut GrpcClient,
    progress: &mut ImportProgress,
    staged_csv_rows: &mut Vec<usize>,
    import_id: &str,
    tables: &[ImportTable],
    header: &ImportHeader,
    rows: Vec<Vec<String>>,
) -> Result<()> {
    let row_count = rows.len();
    for table in tables {
        let mut table_rows = Vec::with_capacity(rows.len());
        for row in &rows {
            let currencies = resolve_import_row_currencies(grpc, &state.target_profile, table, header, row).await?;
            table_rows.push(row_to_table_data(table, header, row, &currencies)?);
        }
        let csv_rows = (progress.rows_imported + 2..progress.rows_imported + row_count + 2)
            .collect::<Vec<_>>();
        if let Err(error) = send_table_chunk(grpc, import_id, table, table_rows).await {
            state.failed_csv_row = failed_row_index(&error)
                .and_then(|index| csv_rows.get(index).copied());
            return Err(error);
        }
        staged_csv_rows.extend(csv_rows);
    }

    progress.rows_imported += row_count;
    progress.last_source_primary_key = rows
        .iter()
        .rev()
        .find_map(|row| source_primary_key(&header.columns, row))
        .unwrap_or_default();
    progress.last_error.clear();
    state.progress = progress.clone();
    state.status_message = format!(
        "Staged {} row(s). Last chunk: {} row(s).",
        progress.rows_imported, row_count
    );
    save_progress(progress)?;
    Ok(())
}

async fn send_table_chunk(
    grpc: &mut GrpcClient,
    import_id: &str,
    table: &ImportTable,
    rows: Vec<TableDataImportRow>,
) -> Result<()> {
    let request = table.contract.stage_request(import_id.to_string(), table.name.clone(), rows);
    grpc.stage_table_data_import(request).await?;
    Ok(())
}

fn failed_row_index(error: &anyhow::Error) -> Option<usize> {
    error.chain().find_map(|cause| {
        cause.downcast_ref::<tonic::Status>()?
            .metadata()
            .get(common::grpc_error::IMPORT_FAILED_ROW_INDEX_METADATA_KEY)?
            .to_str().ok()?
            .parse().ok()
    })
}

pub fn import_failure_message(error: &anyhow::Error, csv_row: Option<usize>) -> String {
    let status = error.chain().find_map(|cause| cause.downcast_ref::<tonic::Status>());
    let problem = status.and_then(common::grpc_error::import_row_problem);
    let title = problem.as_ref().map(|problem| problem.title.as_str())
        .or_else(|| status.map(tonic::Status::message));
    let fallback = error.to_string();
    let labels = ["import-failure-error", "import-failure-file", "import-failure-database", "import-failure-help", "import-failure-script", "import-failure-inputs", "import-failure-from"]
        .map(|key| format!("{}:", crate::tr!(key)));
    // Indented labels sit two columns in; the longest still keeps one space before its text.
    let width = labels.iter().map(|label| label.chars().count()).max().unwrap_or(0) + 3;
    let label = |index: usize| format!("{:<width$}", labels[index], width = width - 2);
    let mut lines = vec![format!("{:<width$}{}", labels[0], title.unwrap_or(&fallback), width = width)];
    let mut file = csv_row.map(|row| format!("{} {}", crate::tr!("import-failure-row"), row)).unwrap_or_default();
    if let Some(problem) = &problem {
        if !problem.column.is_empty() {
            if !file.is_empty() {
                file.push_str(", ");
            }
            file.push_str(&format!("{} {}", crate::tr!("import-failure-column"), problem.column));
        }
        if let Some(received) = &problem.received {
            let value = if received.is_empty() {
                crate::tr!("import-failure-empty")
            } else {
                format!("\"{}\"", received)
            };
            file.push_str(&format!(" = {}", value));
        }
    }
    if !file.is_empty() {
        lines.push(format!("  {}{}", label(1), file));
    }
    if let Some(problem) = &problem {
        if !problem.database.is_empty() {
            lines.push(format!("  {}{}", label(2), problem.database));
        }
        if !problem.database_source.is_empty() {
            lines.push(format!("  {}{}", label(6), problem.database_source));
        }
        if !problem.script.is_empty() {
            lines.push(format!("  {}{}", label(4), problem.script));
        }
        for (index, input) in problem.script_inputs.iter().enumerate() {
            let value = if !input.aggregate.is_empty() {
                crate::tr!("import-failure-aggregate", "operation" => input.aggregate.as_str(), "table" => input.table.as_str(), "column" => input.column.as_str(), "count" => input.aggregated_rows, "value" => input.value.as_str())
            } else {
                let row = input.row.as_ref().map(|row| format!("{} → ", row_name(row))).unwrap_or_default();
                let value = if input.value.is_empty() { crate::tr!("import-failure-empty") } else { input.value.clone() };
                format!("{}{} = {}", row, input.column, value)
            };
            let input_label = if index == 0 { label(5) } else { " ".repeat(width - 2) };
            lines.push(format!("  {}{}", input_label, value));
        }
        if !problem.help.is_empty() {
            lines.push(format!("  {}{}", label(3), problem.help));
        }
    }
    lines.join("\n")
}

/// A stored row the way `Table:id` opens it, with what the row displays.
fn row_name(row: &common::proto::kompress::tables_data::ImportRowReference) -> String {
    if row.label.is_empty() {
        crate::tr!("import-failure-row-plain", "table" => row.table.as_str(), "id" => row.row_id)
    } else {
        crate::tr!("import-failure-row-shown", "table" => row.table.as_str(), "id" => row.row_id, "label" => row.label.as_str())
    }
}

fn validate_csv_path(state: &ImportData) -> Result<()> {
    if state.csv_path.trim().is_empty() {
        bail!(crate::tr!("error-csv-path-required"));
    }
    Ok(())
}

fn resolve_export_head_path(
    state: &ImportData,
    target_tables: &[String],
    client_paths: &ClientPaths,
    output_dir: &Path,
) -> Result<PathBuf> {
    if state.csv_path.trim().is_empty() {
        bail!(crate::tr!("error-csv-path-required"));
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

    let filename = crate::config::storage::sanitise_generated_filename(&filename);
    client_paths.resolve_output_path(output_dir, None, &filename)
}

fn path_points_to_directory(path: &Path) -> bool {
    path.is_dir() || path.to_string_lossy().ends_with(std::path::MAIN_SEPARATOR)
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

fn source_primary_key(headers: &[String], row: &[String]) -> Option<String> {
    headers
        .iter()
        .position(|header| header == "id")
        .and_then(|index| row.get(index))
        .filter(|value| !value.is_empty())
        .cloned()
}

fn progress_path() -> Result<PathBuf> {
    Ok(ClientPaths::discover()?.import_progress_file())
}

fn save_progress(progress: &ImportProgress) -> Result<()> {
    let path = progress_path()?;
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

    fn target(table_id: i64, import_revision: i64) -> ResolvedImportTarget {
        use common::proto::kompress::table_structure::GetTableImportDescriptorResponse;
        ResolvedImportTarget {
            profile_name: "firma".into(),
            tables: vec![ImportTable::from_descriptor(GetTableImportDescriptorResponse {
                table_name: "sklad".into(), table_id, import_revision, ..Default::default()
            }).unwrap()],
            header: ImportHeader { table_headers: Vec::new(), columns: Vec::new() },
        }
    }

    #[test]
    fn an_import_refuses_a_table_that_changed_or_was_replaced_after_the_preview() {
        let reviewed = ReviewedImport::new(" sklad.csv ", &target(41, 6));
        assert!(reviewed.ensure_current("sklad.csv", &target(41, 6)).is_ok());

        let changed = reviewed.ensure_current("sklad.csv", &target(41, 7)).unwrap_err().to_string();
        assert_eq!(changed, crate::tr!("import-contract-changed", "table" => "sklad"));
        // A recreated table can have any revision, also the previewed one.
        for revision in [6, 1] {
            let replaced = reviewed.ensure_current("sklad.csv", &target(42, revision)).unwrap_err().to_string();
            assert_eq!(replaced, crate::tr!("import-contract-replaced", "table" => "sklad"));
        }

        assert!(reviewed.ensure_current("other.csv", &target(42, 1)).is_ok());
        assert!(reviewed.ensure_current("sklad.csv", &ResolvedImportTarget {
            profile_name: "other".into(), ..target(42, 1)
        }).is_ok());
    }

    #[test]
    fn every_staged_chunk_names_the_previewed_table_and_revision() {
        let target = target(i64::MAX, 9_007_199_254_740_993);
        for table in &target.tables {
            for _chunk in 0..2 {
                let request = table.contract.stage_request("import".into(), table.name.clone(), Vec::new());
                assert_eq!(request.table_name, "sklad");
                assert_eq!((request.table_id, request.expected_import_revision), (i64::MAX, 9_007_199_254_740_993));
            }
        }
    }

    #[test]
    fn import_failure_preserves_problem_and_row_through_context() {
        let problem = common::proto::kompress::tables_data::ImportRowProblem {
            title: "linked record not found".to_string(),
            column: "C.Zakazky".to_string(),
            received: Some(" 1003 ".to_string()),
            database: "table Zakazka: no matching row".to_string(),
            help: "import Zakazka first".to_string(),
            ..Default::default()
        };
        let mut status = common::grpc_error::with_import_row_problem(
            tonic::Status::invalid_argument("fallback"), &problem,
        );
        status.metadata_mut().insert(
            common::grpc_error::IMPORT_FAILED_ROW_INDEX_METADATA_KEY,
            "1".parse().unwrap(),
        );
        let error = anyhow::Error::new(status).context("staging failed");
        let rows = [10002, 10003];
        let csv_row = failed_row_index(&error).and_then(|index| rows.get(index).copied());
        let message = import_failure_message(&error, csv_row);

        assert_eq!(csv_row, Some(10003));
        assert!(message.contains("linked record not found"));
        assert!(message.contains("10003"));
        assert!(message.contains("C.Zakazky = \" 1003 \""));
        assert!(message.contains(&problem.database));
        assert!(message.contains(&problem.help));
        assert!(!message.contains("staging failed"));
    }

    #[test]
    fn import_failure_shows_script_reads_and_exact_database_row() {
        use common::proto::kompress::tables_data::{ImportRowProblem, ImportRowReference, ImportScriptInput};
        let row = ImportRowReference {
            profile_name: "global".into(), table: "Skladova_karta".into(), row_id: 12,
            label: "Karta 12".into(), column: "Nakupna_cena".into(),
        };
        let mut inputs = vec![
            ImportScriptInput { column: "JPC".into(), value: "4.13".into(), ..Default::default() },
            ImportScriptInput { column: "PocetMJ".into(), value: "3".into(), ..Default::default() },
            ImportScriptInput { column: "Nakupna_cena".into(), value: "1.20".into(), row: Some(row.clone()), ..Default::default() },
            ImportScriptInput { table: "Polozky".into(), column: "PC".into(), value: "12.39".into(), aggregate: "sum".into(), aggregated_rows: 3, ..Default::default() },
        ];
        inputs.extend((0..30).map(|index| ImportScriptInput { column: format!("Input{index}"), value: index.to_string(), ..Default::default() }));
        let problem = ImportRowProblem {
            title: "value differs from the calculated one".into(), column: "PC".into(),
            database: "script for PC calculates \"12.39\"".into(), database_row: Some(row),
            script: "(money-mul JPC PocetMJ)".into(), script_inputs: inputs,
            help: "fix the value".into(), ..Default::default()
        };
        let error = anyhow::Error::new(common::grpc_error::with_import_row_problem(
            tonic::Status::invalid_argument("fallback"), &problem,
        ));
        let message = import_failure_message(&error, Some(5));
        assert!(message.contains(&problem.script));
        assert!(message.contains("JPC = 4.13"));
        assert!(message.contains("PocetMJ = 3"));
        let shown = crate::tr!("import-failure-row-shown", "table" => "Skladova_karta", "id" => 12, "label" => "Karta 12");
        assert!(message.contains(&format!("{shown} → Nakupna_cena = 1.20")));
        assert!(message.contains(&crate::tr!("import-failure-aggregate", "operation" => "sum", "table" => "Polozky", "column" => "PC", "count" => 3, "value" => "12.39")));
        assert!(message.contains("Input29 = 29"));
        let positions: Vec<_> = [problem.script.as_str(), "JPC = 4.13", "PocetMJ = 3", "Input29 = 29", problem.help.as_str()]
            .map(|text| message.find(text).unwrap()).into();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
        let starts: Vec<_> = message.lines().skip(1).filter_map(|line| line.find("JPC =").or_else(|| line.find("PocetMJ ="))).collect();
        assert_eq!(starts.len(), 2);
        assert_eq!(starts[0], starts[1]);
    }

    #[test]
    fn import_failure_names_linked_database_row_without_script_details() {
        let problem = common::proto::kompress::tables_data::ImportRowProblem {
            database: "Odberatel = \"Firma s.r.o.\"".into(),
            database_source: "Zakazka:9007199254740993 shown as \"1003\" → Odberatel, via C.Zakazky".into(),
            database_row: Some(common::proto::kompress::tables_data::ImportRowReference {
                profile_name: "profile".into(), table: "Zakazka".into(), row_id: 9007199254740993,
                label: "1003".into(), column: "Odberatel".into(),
            }),
            ..Default::default()
        };
        let error = anyhow::Error::new(common::grpc_error::with_import_row_problem(
            tonic::Status::invalid_argument("fallback"), &problem,
        ));
        let message = import_failure_message(&error, None);
        let lines: Vec<_> = message.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[1].ends_with(&problem.database));
        assert!(lines[2].ends_with(&problem.database_source));
        // Every label keeps a space before its text, the longest included.
        let starts: Vec<_> = lines.iter().map(|line| line.find(':').unwrap() + 1).collect();
        assert!(lines.iter().zip(&starts).all(|(line, start)| line[*start..].starts_with(' ')));
        let text_columns: Vec<_> = lines[1..].iter().map(|line| line.chars().count() - line[line.find(':').unwrap() + 1..].trim_start().chars().count()).collect();
        assert!(text_columns.windows(2).all(|pair| pair[0] == pair[1]));
    }

    #[test]
    fn import_failure_localizes_empty_cells_without_quotes() {
        let problem = common::proto::kompress::tables_data::ImportRowProblem {
            title: "value required".to_string(),
            received: Some(String::new()),
            ..Default::default()
        };
        let error = anyhow::Error::new(common::grpc_error::with_import_row_problem(
            tonic::Status::invalid_argument("fallback"), &problem,
        ));
        let message = import_failure_message(&error, None);

        assert_eq!(message.lines().count(), 2);
        assert!(message.ends_with(&format!(" = {}", crate::tr!("import-failure-empty"))));
        assert!(!message.contains('"'));
    }

    #[test]
    fn import_failure_omits_unknown_details_and_uses_status_message() {
        let error = anyhow::Error::new(tonic::Status::internal("import unavailable"))
            .context("gRPC call failed");
        let message = import_failure_message(&error, None);

        assert_eq!(message.lines().count(), 1);
        assert!(message.ends_with("import unavailable"));
        assert_eq!(failed_row_index(&error), None);
    }

    #[test]
    fn export_head_path_uses_csv_stem() {
        let mut state = ImportData::new("profile".to_string(), "table".to_string());
        state.csv_path = "data.csv".to_string();
        let root = std::env::temp_dir().join("kompress_export_head_path_stem");
        let paths = ClientPaths::from_roots(root.clone(), root.clone(), root.clone());

        let path = resolve_export_head_path(&state, &state.target_tables, &paths, &root).unwrap();

        assert!(path.starts_with(&root));
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("data_export_head_")
        );
        assert!(path.to_string_lossy().ends_with(".csv"));
    }

    #[test]
    fn export_head_path_uses_directory_when_csv_name_is_not_specified() {
        let mut state = ImportData::new("profile".to_string(), "table".to_string());
        state.csv_path = format!("folder{}", std::path::MAIN_SEPARATOR);
        let root = std::env::temp_dir().join("kompress_export_head_path_directory");
        let paths = ClientPaths::from_roots(root.clone(), root.clone(), root.clone());

        let path = resolve_export_head_path(&state, &state.target_tables, &paths, &root).unwrap();

        assert!(path.starts_with(&root));
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("export_head_")
        );
        assert!(path.to_string_lossy().ends_with(".csv"));
    }
}
