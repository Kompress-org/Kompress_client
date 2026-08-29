use crate::config::storage::ClientPaths;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::pages::import_export::common::csv::{CsvRecordReader, write_csv_record};
use crate::pages::import_export::common::schema::{
    column_type_map, csv_value_to_proto, exportable_columns,
};
use crate::pages::import_export::import::data::{CsvPreview, ImportData, ImportProgress};
use crate::pages::import_export::import::state::ImportPageState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Context, Result, anyhow, bail};
use common::proto::komp_ac::table_definition::ProfileTreeResponse;
use common::proto::komp_ac::tables_data::{StageTableDataImportRequest, TableDataImportRow};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use tokio::spawn;

const IMPORT_CHUNK_SIZE: usize = 10_000;
const PREVIEW_ROW_LIMIT: usize = 10;

pub struct ImportResult {
    pub state: ImportData,
    pub result: Result<String>,
}

pub fn handle_preview_csv_action(
    page: &mut ImportPageState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
) {
    page.sync_from_editor();
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(preview_csv(
            &mut page.state,
            &mut state.profile_tree,
            grpc,
        ))
    });
    match result {
        Ok(message) => state.interaction.command_message = message,
        Err(error) => {
            page.state.status_message =
                crate::tr!("status-preview-failed", "error" => error.to_string());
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
    let client_paths = state.client_paths.clone();
    let output_dir = state.output_dir.clone();
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(export_import_head(
            &mut page.state,
            &mut state.profile_tree,
            grpc,
            &client_paths,
            &output_dir,
        ))
    });
    match result {
        Ok(message) => state.interaction.command_message = message,
        Err(error) => {
            page.state.status_message =
                crate::tr!("status-export-head-failed", "error" => error.to_string());
            state.interaction.command_message = page.state.status_message.clone();
        }
    }
    page.sync_editor_from_state();
}

pub fn handle_import_csv_action(
    page: &mut ImportPageState,
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    grpc: &mut GrpcClient,
) {
    page.sync_from_editor();
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-import-title"),
        crate::tr!("loading-processing-csv"),
    ));
    state.interaction.command_message = crate::tr!("loading-processing-csv");

    let mut import_state = page.state.clone();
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
    let mut writer = BufWriter::new(file);
    let tables = load_import_tables(state, grpc, &target_tables).await?;
    let table_headers = table_header_row(&tables);
    let headers = column_header_row(&tables);
    write_csv_record(&mut writer, &profile_header_row(&state.target_profile))?;
    write_csv_record(&mut writer, &table_headers)?;
    write_csv_record(&mut writer, &headers)?;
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
    let mut reader = CsvRecordReader::new(BufReader::new(file));
    let resolved =
        resolve_import_target_from_reader(state, profile_tree, grpc, &mut reader).await?;
    let mut rows = Vec::new();
    while rows.len() < PREVIEW_ROW_LIMIT {
        let Some(row) = reader.next_record()? else {
            break;
        };
        rows.push(row);
    }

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
    validate_csv_path(state)?;

    let file = File::open(state.csv_path.trim())
        .with_context(|| format!("Failed to open CSV '{}'", state.csv_path.trim()))?;
    let mut reader = CsvRecordReader::new(BufReader::new(file));
    let resolved =
        resolve_import_target_from_reader(state, profile_tree, grpc, &mut reader).await?;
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
            let _ = grpc.abort_table_data_import(import_id).await;
            return Err(error);
        }
    };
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

#[derive(Debug)]
struct ImportTable {
    name: String,
    revision: i64,
    columns: Vec<String>,
    type_map: HashMap<String, String>,
}

#[derive(Debug)]
struct ImportHeader {
    table_headers: Vec<String>,
    columns: Vec<String>,
}

#[derive(Debug)]
struct ResolvedImportTarget {
    tables: Vec<ImportTable>,
    header: ImportHeader,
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

async fn resolve_import_target_from_reader<R: std::io::BufRead>(
    state: &mut ImportData,
    profile_tree: &mut ProfileTreeResponse,
    grpc: &mut GrpcClient,
    reader: &mut CsvRecordReader<R>,
) -> Result<ResolvedImportTarget> {
    ensure_profile_tree_loaded(profile_tree, grpc).await?;

    let mut first = reader
        .next_record()?
        .ok_or_else(|| anyhow!(crate::tr!("error-csv-empty")))?;
    if let Some(profile_name) = parse_profile_header(&first) {
        if !state.target_profile.trim().is_empty() && state.target_profile != profile_name {
            bail!(
                "CSV profile '{}' does not match selected profile '{}'",
                profile_name,
                state.target_profile
            );
        }
        state.target_profile = profile_name;
        first = reader
            .next_record()?
            .ok_or_else(|| anyhow!(crate::tr!("error-csv-missing-table-column-header")))?;
    }
    let mut second = None;
    let mut candidates = Vec::new();
    let profiles = candidate_profiles(profile_tree, state.target_profile.trim())?;
    let selected_tables = state.target_tables();

    if !selected_tables.is_empty() {
        for profile in profiles {
            if !profile_has_tables(profile, &selected_tables) {
                continue;
            }
            let tables =
                load_import_tables_for_profile(profile.name.clone(), grpc, &selected_tables)
                    .await?;
            if let Some(header) = match_selected_header(&first, &mut second, &tables, reader)? {
                candidates.push((profile.name.clone(), tables, header));
            }
        }
    } else {
        for profile in profiles {
            if let Some((tables, header)) = infer_multi_table_header(
                profile.name.clone(),
                grpc,
                profile,
                &first,
                &mut second,
                reader,
            )
            .await?
            {
                candidates.push((profile.name.clone(), tables, header));
            }

            for table in &profile.tables {
                let table_names = vec![table.name.clone()];
                let tables =
                    load_import_tables_for_profile(profile.name.clone(), grpc, &table_names)
                        .await?;
                if first == column_header_row(&tables) {
                    candidates.push((
                        profile.name.clone(),
                        tables,
                        ImportHeader {
                            table_headers: Vec::new(),
                            columns: first.clone(),
                        },
                    ));
                }
            }
        }
    }

    let (profile_name, tables, header) = match candidates.len() {
        0 => bail!(crate::tr!("error-csv-header-no-match")),
        1 => candidates.remove(0),
        _ => {
            let labels = candidates
                .iter()
                .map(|(profile_name, tables, _)| {
                    format!(
                        "{} / {}",
                        profile_name,
                        tables
                            .iter()
                            .map(|table| table.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
                .collect::<Vec<_>>();
            bail!(
                "CSV header is ambiguous. Select profile/table before importing. Matches: {}",
                labels.join("; ")
            )
        }
    };

    state.target_profile = profile_name;
    state.target_table = tables
        .iter()
        .map(|table| table.name.clone())
        .collect::<Vec<_>>()
        .join(", ");
    state.target_tables = tables.iter().map(|table| table.name.clone()).collect();
    state.source_table = state.target_table.clone();
    Ok(ResolvedImportTarget { tables, header })
}

async fn load_import_tables(
    state: &ImportData,
    grpc: &mut GrpcClient,
    target_tables: &[String],
) -> Result<Vec<ImportTable>> {
    if state.target_profile.trim().is_empty() || target_tables.is_empty() {
        bail!(crate::tr!("error-import-profile-table-required"));
    }

    load_import_tables_for_profile(state.target_profile.clone(), grpc, target_tables).await
}

async fn load_import_tables_for_profile(
    profile_name: String,
    grpc: &mut GrpcClient,
    target_tables: &[String],
) -> Result<Vec<ImportTable>> {
    let mut tables = Vec::new();
    for table_name in target_tables {
        let descriptor = grpc
            .get_table_import_descriptor(profile_name.clone(), table_name.clone())
            .await
            .with_context(|| format!("Failed to load import descriptor for table '{}'", table_name))?;
        let schema = grpc
            .get_table_structure(profile_name.clone(), table_name.clone())
            .await
            .with_context(|| format!("Failed to load structure for table '{}'", table_name))?;
        tables.push(ImportTable {
            name: table_name.clone(),
            revision: descriptor.table_revision,
            columns: exportable_columns(&schema),
            type_map: column_type_map(&schema),
        });
    }
    Ok(tables)
}

async fn ensure_profile_tree_loaded(
    profile_tree: &mut ProfileTreeResponse,
    grpc: &mut GrpcClient,
) -> Result<()> {
    if profile_tree.profiles.is_empty() {
        *profile_tree = grpc.get_profile_tree().await?;
    }
    if profile_tree.profiles.is_empty() {
        bail!(crate::tr!("error-no-profiles-for-import"));
    }
    Ok(())
}

fn candidate_profiles<'a>(
    profile_tree: &'a ProfileTreeResponse,
    selected_profile: &str,
) -> Result<Vec<&'a common::proto::komp_ac::table_definition::profile_tree_response::Profile>> {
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

fn profile_has_tables(
    profile: &common::proto::komp_ac::table_definition::profile_tree_response::Profile,
    table_names: &[String],
) -> bool {
    table_names
        .iter()
        .all(|table_name| profile.tables.iter().any(|table| table.name == *table_name))
}

fn match_selected_header<R: std::io::BufRead>(
    first: &[String],
    second: &mut Option<Vec<String>>,
    tables: &[ImportTable],
    reader: &mut CsvRecordReader<R>,
) -> Result<Option<ImportHeader>> {
    if tables.len() == 1 {
        if first == table_header_row(tables) {
            let second = read_second_header(second, reader)?;
            return Ok(
                (second == &column_header_row(tables)).then(|| ImportHeader {
                    table_headers: first.to_vec(),
                    columns: second.clone(),
                }),
            );
        }

        return Ok((first == column_header_row(tables)).then(|| ImportHeader {
            table_headers: Vec::new(),
            columns: first.to_vec(),
        }));
    }

    if first != table_header_row(tables) {
        return Ok(None);
    }
    let second = read_second_header(second, reader)?;

    Ok(
        (second == &column_header_row(tables)).then(|| ImportHeader {
            table_headers: first.to_vec(),
            columns: second.clone(),
        }),
    )
}

async fn infer_multi_table_header<R: std::io::BufRead>(
    profile_name: String,
    grpc: &mut GrpcClient,
    profile: &common::proto::komp_ac::table_definition::profile_tree_response::Profile,
    first: &[String],
    second: &mut Option<Vec<String>>,
    reader: &mut CsvRecordReader<R>,
) -> Result<Option<(Vec<ImportTable>, ImportHeader)>> {
    let table_names = consecutive_table_names(first);
    if table_names.is_empty() || !profile_has_tables(profile, &table_names) {
        return Ok(None);
    }

    let tables = load_import_tables_for_profile(profile_name, grpc, &table_names).await?;
    if first != table_header_row(&tables) {
        return Ok(None);
    }

    let second = read_second_header(second, reader)?;
    if second != &column_header_row(&tables) {
        return Ok(None);
    }

    Ok(Some((
        tables,
        ImportHeader {
            table_headers: first.to_vec(),
            columns: second.clone(),
        },
    )))
}

fn consecutive_table_names(values: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    for value in values {
        if value.is_empty() {
            return Vec::new();
        }
        if names.last() != Some(value) {
            names.push(value.clone());
        }
    }
    names
}

fn read_second_header<'a, R: std::io::BufRead>(
    second: &'a mut Option<Vec<String>>,
    reader: &mut CsvRecordReader<R>,
) -> Result<&'a Vec<String>> {
    if second.is_none() {
        *second = Some(
            reader
                .next_record()?
                .ok_or_else(|| anyhow!(crate::tr!("error-csv-missing-column-header")))?,
        );
    }
    Ok(second.as_ref().expect("second header was inserted"))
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

fn profile_header_row(profile_name: &str) -> Vec<String> {
    vec![profile_name.to_string()]
}

fn parse_profile_header(row: &[String]) -> Option<String> {
    if row.len() == 1 && !row[0].trim().is_empty() {
        Some(row[0].trim().to_string())
    } else {
        None
    }
}

async fn send_data_row_chunk(
    state: &mut ImportData,
    grpc: &mut GrpcClient,
    progress: &mut ImportProgress,
    import_id: &str,
    tables: &[ImportTable],
    header: &ImportHeader,
    rows: Vec<Vec<String>>,
) -> Result<()> {
    let row_count = rows.len();
    for table in tables {
        let table_rows = rows
            .iter()
            .map(|row| row_to_table_data(table, header, row))
            .collect::<Result<Vec<_>>>()?;
        send_table_chunk(state, grpc, import_id, table, table_rows).await?;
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
    state: &mut ImportData,
    grpc: &mut GrpcClient,
    import_id: &str,
    table: &ImportTable,
    rows: Vec<TableDataImportRow>,
) -> Result<()> {
    let request = StageTableDataImportRequest {
        import_id: import_id.to_string(),
        table_name: table.name.clone(),
        rows,
        expected_table_revision: table.revision,
    };

    match grpc.stage_table_data_import(request).await {
        Ok(_) => Ok(()),
        Err(error) => {
            let message = format!("{error:#?}");
            state.progress.last_error = message.clone();
            state.status_message = format!(
                "Import stopped while staging table '{}': {}",
                table.name, message
            );
            Err(anyhow!(state.status_message.clone()))
        }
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

fn row_to_table_data(
    table: &ImportTable,
    header: &ImportHeader,
    row: &[String],
) -> Result<TableDataImportRow> {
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
        // A cell is sent exactly as the file supplied it. Trimming here would
        // make an imported value differ from what the file visibly contains,
        // and would let the CSV path accept spellings the form path rejects.
        let raw = row.get(index).map(String::as_str).unwrap_or("");
        data.insert(target_column.clone(), csv_value_to_proto(raw, data_type)?);
    }
    Ok(TableDataImportRow { data })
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

    #[test]
    fn export_head_path_uses_csv_stem() {
        let mut state = ImportData::new("profile".to_string(), "table".to_string());
        state.csv_path = "data.csv".to_string();
        let root = std::env::temp_dir().join("komp_ac_export_head_path_stem");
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
        let root = std::env::temp_dir().join("komp_ac_export_head_path_directory");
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
