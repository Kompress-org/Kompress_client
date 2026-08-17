//! Shared table/object picker with filtering scopes.
//!
//! Query syntax:
//! - Plain text: fuzzy search across all entry fields
//! - `%profile <name>`: filter by profile name
//! - `%table <name>`: filter by table name
//! - `%dependency <name>` or `%dep <name>`: filter by table dependencies
//! - `%column <name>` or `%col <name>`: filter by column names
//! - `%script <term>`: filter by script name, description, or code
//!
//! Multiple scopes can be combined: `inv %profile finance %dep customer`

use crate::focus_manager::FocusManagerExt;
use crate::pages::admin::admin::state::{AdminState, AdminTableEntry};
use crate::pages::forms::scripts::{FormScriptDependencyKind, FormTableScript};
use crate::picker::{
    AdminObjectPickerState, ClientPickerExt, PickerData, PickerEntry, PickerField, PickerScope,
    client_field_weights,
    query::{PickerCommandArgument, PickerCommandSpec, parse_picker_command_query_with_specs},
};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::table_scope::TableCatalog;
use crate::utils::columns::is_system_column;
use common::proto::komp_ac::search::{ColumnConstraint, MatchMode, search_response::Hit};
use common::proto::komp_ac::table_definition::profile_tree_response::Profile;
use std::collections::{HashMap, HashSet};

const ADMIN_PICKER_ROW_RESULT_LIMIT: u32 = 25;

#[derive(Debug, Clone)]
pub struct AsyncAdminObjectPickerRowsResult {
    pub profile_name: String,
    pub request_id: u64,
    pub result: Result<Vec<AdminObjectPickerRowHit>, String>,
}

#[derive(Debug, Clone)]
pub struct AdminObjectPickerRowHit {
    pub hit: Hit,
    pub matched_column: Option<String>,
}

pub fn build_admin_picker(app_state: &AppState, admin_state: &AdminState) -> PickerData {
    build_admin_picker_from_profiles(
        app_state,
        admin_state,
        &app_state.profile_tree.profiles,
    )
}

fn build_admin_picker_from_profiles(
    app_state: &AppState,
    admin_state: &AdminState,
    profiles: &[Profile],
) -> PickerData {
    let cached_columns = collect_cached_columns(app_state, admin_state);
    let cached_scripts = collect_cached_scripts(app_state);

    let mut entries = Vec::new();

    for profile in profiles {
        for table in &profile.tables {
            let key = table_key(&profile.name, &table.name);
            let columns = cached_columns.get(&key).cloned().unwrap_or_default();
            let scripts = cached_scripts.get(&key).cloned().unwrap_or_default();
            // The profile the server stores the table in. A global table is
            // listed under every profile, so the enclosing group's name is not
            // its owner.
            let owner_profile: &str = &table.profile_name;

            entries.push(build_table_entry(
                owner_profile,
                &table.name,
                &table
                    .depends_on
                    .iter()
                    .map(|dependency| dependency.table_name.clone())
                    .collect::<Vec<_>>(),
                &columns,
                &scripts,
            ));
        }
    }

    let mut picker = PickerData::with_entries(entries).with_field_weights(client_field_weights());
    picker.title = Some(crate::tr!("picker-admin-title"));
    picker.query_placeholder = crate::tr!("picker-admin-placeholder");
    picker.empty_preview = crate::tr!("picker-no-admin-objects");
    picker.set_scopes(vec![
        PickerScope::new(
            "profile",
            crate::tr!("object-type-profile"),
            vec!["profile".to_string()],
        )
        .with_completion_key("profile"),
        PickerScope::new(
            "table",
            crate::tr!("object-type-table"),
            vec!["table".to_string()],
        )
        .with_completion_key("table"),
        PickerScope::new(
            "dependency",
            crate::tr!("object-type-dependency"),
            vec!["dependency".to_string()],
        )
        .with_aliases(["dep"])
        .with_completion_key("dependency"),
        PickerScope::new(
            "column",
            crate::tr!("object-type-column"),
            vec!["column".to_string()],
        )
        .with_aliases(["col"])
        .with_completion_key("column"),
        PickerScope::new(
            "data",
            crate::tr!("object-type-data"),
            vec!["data".to_string()],
        )
        .with_completion_key("data"),
        PickerScope::new(
            "script",
            crate::tr!("object-type-script"),
            vec![
                "script".to_string(),
                "description".to_string(),
                "code".to_string(),
                "column".to_string(),
            ],
        )
        .with_completion_key("script"),
    ]);
    if let Some(profile_name) = admin_state
        .selected_profile_index
        .and_then(|index| admin_state.profiles.get(index))
    {
        picker.set_implicit_scope("profile", profile_name);
    }
    picker.set_selected_source_index(find_selected_table_entry_source_index(&picker, admin_state));
    picker
}

pub fn build_admin_picker_for_catalog(
    app_state: &AppState,
    catalog: &TableCatalog,
    selected_table_name: Option<&str>,
    current_columns: &[String],
) -> PickerData {
    let profile_name = catalog.scope.profile_name();
    let mut admin_state = AdminState::default();
    admin_state.set_profiles(vec![profile_name.to_string()]);
    admin_state.selected_profile_index = Some(0);
    admin_state.profile_list_state.select(Some(0));
    admin_state.set_current_tables(
        catalog
            .tables
            .iter()
            .map(|table| AdminTableEntry {
                id: table.id,
                name: table.name.clone(),
            })
            .collect(),
    );
    if let Some(table_index) = selected_table_name.and_then(|selected| {
        admin_state
            .current_tables
            .iter()
            .position(|table| table.name == selected)
    }) {
        admin_state.selected_table_index = Some(table_index);
        admin_state.table_list_state.select(Some(table_index));
        if let Some(table) = admin_state.current_tables.get(table_index) {
            admin_state.current_columns_table_id = Some(table.id);
            admin_state.current_columns = current_columns.to_vec();
        }
    }

    let profiles = vec![Profile {
        name: profile_name.to_string(),
        tables: catalog.tables.clone(),
    }];
    let mut picker = build_admin_picker_from_profiles(app_state, &admin_state, &profiles);
    picker.set_implicit_scope("profile", "");
    let table_entries = picker.rows.entries().to_vec();
    picker.set_selected_source_index(selected_table_name.and_then(|selected| {
        table_entries.iter().position(|entry| {
            entry
                .fields
                .iter()
                .any(|field| field.key == "table" && field.value == selected)
        })
    }));
    picker.set_admin_object_mode(AdminObjectPickerState::new(
        profile_name.to_string(),
        table_entries,
    ));
    picker
}

pub fn build_admin_picker_for_profile(
    app_state: &AppState,
    profile_name: &str,
    selected_table_name: Option<&str>,
    current_columns: &[String],
) -> PickerData {
    let mut admin_state = AdminState::default();
    admin_state.set_profiles(
        app_state
            .profile_tree
            .profiles
            .iter()
            .map(|profile| profile.name.clone())
            .collect(),
    );

    if let Some(profile_index) = app_state
        .profile_tree
        .profiles
        .iter()
        .position(|profile| profile.name == profile_name)
    {
        admin_state.selected_profile_index = Some(profile_index);
        admin_state.profile_list_state.select(Some(profile_index));

        if let Some(profile) = app_state.profile_tree.profiles.get(profile_index) {
            let current_tables = profile
                .tables
                .iter()
                .map(|table| AdminTableEntry {
                    id: table.id,
                    name: table.name.clone(),
                })
                .collect::<Vec<_>>();
            admin_state.set_current_tables(current_tables);

            if let Some(selected_table_name) = selected_table_name {
                if let Some(table_index) = admin_state
                    .current_tables
                    .iter()
                    .position(|table| table.name == selected_table_name)
                {
                    admin_state.selected_table_index = Some(table_index);
                    admin_state.table_list_state.select(Some(table_index));
                    if let Some(table) = admin_state.current_tables.get(table_index) {
                        admin_state.current_columns_table_id = Some(table.id);
                        admin_state.current_columns = current_columns.to_vec();
                    }
                }
            }
        }
    }

    let mut picker = build_admin_picker(app_state, &admin_state);
    let table_entries = profile_table_entries(picker.rows.entries(), profile_name);
    picker.set_entries(table_entries.clone());
    picker.set_implicit_scope("profile", profile_name);
    picker.set_selected_source_index(find_selected_table_entry_source_index(
        &picker,
        &admin_state,
    ));
    picker.set_admin_object_mode(AdminObjectPickerState::new(
        profile_name.to_string(),
        table_entries,
    ));
    picker
}

pub fn selected_table_target(picker: &PickerData) -> Option<(String, String)> {
    let entry = picker.selected_entry()?;
    let is_table = entry
        .fields
        .iter()
        .any(|field| field.key == "kind" && field.value == "table");
    if !is_table {
        return None;
    }

    let profile_name = entry
        .fields
        .iter()
        .find(|field| field.key == "profile")
        .map(|field| field.value.clone())?;
    let table_name = entry
        .fields
        .iter()
        .find(|field| field.key == "table")
        .map(|field| field.value.clone())?;

    Some((profile_name, table_name))
}

pub fn selected_row_target(picker: &PickerData) -> Option<(String, String, i64)> {
    let profile_name = picker.admin_object_mode_ref()?.profile_name.clone();
    let entry = picker.selected_entry()?;
    let is_row = entry
        .fields
        .iter()
        .any(|field| field.key == "kind" && field.value == "row");
    if !is_row {
        return None;
    }

    let table_name = entry
        .fields
        .iter()
        .find(|field| field.key == "table")
        .map(|field| field.value.clone())?;
    let record_id = entry
        .fields
        .iter()
        .find(|field| field.key == "record_id")
        .and_then(|field| field.value.parse::<i64>().ok())?;

    Some((profile_name, table_name, record_id))
}

#[derive(Debug, Clone)]
struct AdminRowSearchQuery {
    column_query: Option<String>,
    data_query: String,
}

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
struct ColumnSearchTarget {
    table_name: String,
    column_name: String,
}

pub fn schedule_admin_object_picker_row_search(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    picker: &mut PickerData,
) {
    let query = picker.input.text().to_string();
    let Some(mode) = picker.admin_object_mode_ref() else {
        return;
    };

    let profile_name = mode.profile_name.clone();
    let table_entries = admin_object_table_entries_for_query(mode, &query);
    let request_id = mode.request_id.wrapping_add(1);
    let loading = mode.loading;
    let showing_rows = mode.showing_rows;
    let last_dispatched_query = mode.last_dispatched_query.clone();

    let Some(row_query) = parse_admin_row_search_query(&query) else {
        if showing_rows || picker.rows.entries() != table_entries {
            if let Some(mode) = picker.admin_object_mode_mut() {
                mode.loading = false;
                mode.showing_rows = false;
                mode.last_dispatched_query = query;
            }
            picker.set_entries(table_entries);
        }
        return;
    };

    if loading && last_dispatched_query == query {
        return;
    }
    if !loading && showing_rows && last_dispatched_query == query {
        return;
    }

    let targets =
        resolve_column_search_targets(app_state, &profile_name, row_query.column_query.as_deref());
    if row_query.column_query.is_some() && targets.is_empty() {
        if let Some(mode) = picker.admin_object_mode_mut() {
            mode.loading = false;
            mode.showing_rows = true;
            mode.last_dispatched_query = query;
        }
        picker.set_entries(Vec::new());
        picker.empty_preview = crate::tr!("picker-no-columns");
        return;
    }

    if let Some(mode) = picker.admin_object_mode_mut() {
        mode.request_id = request_id;
        mode.last_dispatched_query = query;
        mode.loading = true;
        mode.showing_rows = true;
    }
    picker.set_entries(Vec::new());
    picker.empty_preview = crate::tr!("picker-loading-rows");

    let sender = app_state
        .forms_runtime
        .admin_picker_row_result_sender
        .clone();
    let mut grpc_client = grpc_client.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let result =
            perform_admin_row_search(&mut grpc_client, profile_name.clone(), row_query, targets)
                .await
                .map_err(|error| error.to_string());

        let _ = sender.send(AsyncAdminObjectPickerRowsResult {
            profile_name,
            request_id,
            result,
        });
    });
}

pub fn apply_pending_admin_picker_row_results(
    app_state: &mut AppState,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) -> bool {
    let mut needs_redraw = false;

    while let Ok(result) = app_state
        .forms_runtime
        .admin_picker_row_result_receiver
        .try_recv()
    {
        app_state.forms_runtime.finish_job();

        let updated = orchestrator
            .with_picker_mut(|picker| {
                let Some(mode) = picker.admin_object_mode_mut() else {
                    return false;
                };
                if mode.profile_name != result.profile_name || mode.request_id != result.request_id
                {
                    return false;
                }

                mode.loading = false;
                mode.showing_rows = true;

                match result.result {
                    Ok(rows) => {
                        let entries = rows
                            .iter()
                            .map(build_admin_row_picker_entry)
                            .collect::<Vec<_>>();
                        picker.set_entries(entries);
                        picker.empty_preview = if rows.is_empty() {
                            crate::tr!("picker-no-rows")
                        } else {
                            crate::tr!("picker-select-row")
                        };
                    }
                    Err(error) => {
                        picker.set_entries(Vec::new());
                        picker.empty_preview =
                            crate::tr!("status-row-search-failed", "error" => error.to_string());
                        app_state.interaction.command_message =
                            crate::tr!("status-row-search-failed", "error" => error.to_string());
                    }
                }

                true
            })
            .unwrap_or(false);

        if !updated {
            continue;
        }

        needs_redraw = true;
    }

    needs_redraw
}

async fn perform_admin_row_search(
    grpc_client: &mut GrpcClient,
    profile_name: String,
    query: AdminRowSearchQuery,
    targets: Vec<ColumnSearchTarget>,
) -> anyhow::Result<Vec<AdminObjectPickerRowHit>> {
    if query.column_query.is_none() {
        let response = grpc_client
            .search(
                profile_name,
                None,
                query.data_query,
                Vec::new(),
                Some(ADMIN_PICKER_ROW_RESULT_LIMIT),
                None,
                None,
            )
            .await?;

        return Ok(response
            .hits
            .into_iter()
            .map(|hit| AdminObjectPickerRowHit {
                hit,
                matched_column: None,
            })
            .collect());
    }

    let mut columns_by_name: HashMap<String, HashSet<String>> = HashMap::new();
    for target in targets {
        columns_by_name
            .entry(target.column_name)
            .or_default()
            .insert(target.table_name);
    }

    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for (column_name, table_names) in columns_by_name {
        let response = grpc_client
            .search(
                profile_name.clone(),
                None,
                String::new(),
                vec![ColumnConstraint {
                    column: column_name.clone(),
                    query: query.data_query.clone(),
                    mode: MatchMode::Fuzzy as i32,
                }],
                Some(ADMIN_PICKER_ROW_RESULT_LIMIT),
                None,
                None,
            )
            .await?;

        for hit in response.hits {
            if !table_names.contains(&hit.table_name) {
                continue;
            }

            let key = (hit.table_name.clone(), hit.id);
            if seen.insert(key) {
                rows.push(AdminObjectPickerRowHit {
                    hit,
                    matched_column: Some(column_name.clone()),
                });
            }
        }
    }

    rows.sort_by(|left, right| right.hit.score.total_cmp(&left.hit.score));
    rows.truncate(ADMIN_PICKER_ROW_RESULT_LIMIT as usize);
    Ok(rows)
}

fn parse_admin_row_search_query(query: &str) -> Option<AdminRowSearchQuery> {
    let parsed = parse_picker_command_query_with_specs(
        query,
        &[
            PickerCommandSpec::new("column", PickerCommandArgument::Required).with_aliases(["col"]),
            PickerCommandSpec::new("data", PickerCommandArgument::None),
        ],
    );
    let mut column_query = None;
    let mut data_tokens: Vec<String> = Vec::new();
    let mut default_tokens: Vec<String> = Vec::new();

    for clause in parsed.clauses() {
        if clause.is_command(&["column", "col"]) {
            if let Some(column) = clause.argument() {
                column_query = Some(column.to_string());
                data_tokens.extend(clause.selection_query().iter().cloned());
            }
            continue;
        }

        if clause.is_command(&["data"]) {
            data_tokens.extend(clause.terms().into_iter().map(str::to_string));
            continue;
        }

        if let Some(command) = clause.command() {
            default_tokens.push(format!("%{}", command));
        }
        default_tokens.extend(clause.terms().into_iter().map(str::to_string));
    }

    if data_tokens.is_empty() && column_query.is_some() {
        data_tokens.extend(default_tokens);
    }

    let data_query = data_tokens.join(" ").trim().to_string();
    if data_query.is_empty() {
        return None;
    }

    Some(AdminRowSearchQuery {
        column_query,
        data_query,
    })
}

fn resolve_column_search_targets(
    app_state: &AppState,
    profile_name: &str,
    column_query: Option<&str>,
) -> Vec<ColumnSearchTarget> {
    let tables = app_state
        .table_catalog
        .as_ref()
        .filter(|catalog| catalog.scope.profile_name() == profile_name)
        .map(|catalog| catalog.tables.as_slice())
        .or_else(|| {
            app_state
                .profile_tree
                .profiles
                .iter()
                .find(|profile| profile.name == profile_name)
                .map(|profile| profile.tables.as_slice())
        });
    let Some(tables) = tables
    else {
        return Vec::new();
    };

    let normalized_query = column_query.map(|query| query.to_ascii_lowercase());
    let mut targets = Vec::new();
    for table in tables {
        let cache_key = table_key(profile_name, &table.name);
        let Some(structure) = app_state.schema_cache.get(&cache_key) else {
            continue;
        };

        for column in &structure.columns {
            if is_system_column(&column.name) {
                continue;
            }

            let matches_query = normalized_query.as_ref().is_none_or(|query| {
                let column_name = column.name.to_ascii_lowercase();
                column_name.contains(query) || query.contains(&column_name)
            });

            if matches_query {
                targets.push(ColumnSearchTarget {
                    table_name: table.name.clone(),
                    column_name: column.name.clone(),
                });
            }
        }
    }

    targets
}

fn build_admin_row_picker_entry(row: &AdminObjectPickerRowHit) -> PickerEntry {
    let content = parse_row_content(&row.hit);
    let display = row_display_name(&row.hit);
    let label = format!("{}: {}", row.hit.table_name, display);
    let aggregate = content
        .iter()
        .filter(|(key, _)| {
            !matches!(
                key.as_str(),
                "id" | "deleted" | "created_at" | "row_revision"
            )
        })
        .map(|(_, value)| value.clone())
        .collect::<Vec<_>>()
        .join(" ");
    let column_search_text = row
        .matched_column
        .as_ref()
        .map(|column| format!("{} {}", column, aggregate))
        .unwrap_or_else(|| aggregate.clone());

    let mut preview_lines = vec![
        format!("table {}", row.hit.table_name),
        format!("id    {}", row.hit.id),
    ];
    if let Some(column) = &row.matched_column {
        preview_lines.push(format!("match  {}", column));
    }
    if row.hit.score > 0.0 {
        preview_lines.push(format!("score {:.3}", row.hit.score));
    }
    preview_lines.push(String::new());
    preview_lines.push("data".to_string());
    if content.is_empty() {
        preview_lines.push("  (empty)".to_string());
    } else {
        let mut ordered = content.into_iter().collect::<Vec<_>>();
        ordered.sort_by(|left, right| left.0.cmp(&right.0));
        preview_lines.extend(
            ordered
                .into_iter()
                .map(|(key, value)| format!("  {} : {}", key, value)),
        );
    }

    PickerEntry::new(label, preview_lines).with_fields(vec![
        PickerField::new("kind", "row"),
        PickerField::new("record_id", row.hit.id.to_string()),
        PickerField::new("table", &row.hit.table_name),
        PickerField::new("column", column_search_text),
        PickerField::new("data", aggregate),
    ])
}

fn parse_row_content(hit: &Hit) -> HashMap<String, String> {
    serde_json::from_str::<HashMap<String, serde_json::Value>>(&hit.content_json)
        .map(|content| {
            content
                .into_iter()
                .map(|(key, value)| (key, json_value_to_string(&value)))
                .collect()
        })
        .unwrap_or_default()
}

fn row_display_name(hit: &Hit) -> String {
    crate::link_display::link_display(&crate::link_display::hit_display_parts(hit), hit.id)
}

fn json_value_to_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(value) => value.clone(),
        serde_json::Value::Number(value) => value.to_string(),
        serde_json::Value::Bool(value) => value.to_string(),
        _ => String::new(),
    }
}

fn table_key(profile_name: &str, table_name: &str) -> String {
    format!("{profile_name}.{table_name}")
}

fn collect_cached_columns(
    app_state: &AppState,
    admin_state: &AdminState,
) -> HashMap<String, Vec<(String, String)>> {
    let mut columns_by_table = HashMap::new();

    for (cache_key, structure) in &app_state.schema_cache {
        let columns = structure
            .columns
            .iter()
            .filter(|column| !is_system_column(&column.name))
            .map(|column| (column.name.clone(), column.data_type.clone()))
            .collect::<Vec<_>>();
        columns_by_table.insert(cache_key.clone(), columns);
    }

    if let Some(profile_name) = admin_state
        .selected_profile_index
        .and_then(|index| admin_state.profiles.get(index))
        .cloned()
    {
        if let Some(table) = admin_state
            .selected_table_index
            .and_then(|index| admin_state.current_tables.get(index))
        {
            let key = table_key(&profile_name, &table.name);
            columns_by_table.entry(key).or_insert_with(|| {
                admin_state
                    .current_columns
                    .iter()
                    .cloned()
                    .map(|column| (column, "cached".to_string()))
                    .collect()
            });
        }
    }

    columns_by_table
}

fn collect_cached_scripts(app_state: &AppState) -> HashMap<String, Vec<FormTableScript>> {
    let mut scripts_by_table = HashMap::new();

    for editor in app_state.form_editor.values() {
        let form_state = editor.data_provider();
        if form_state.table_scripts.is_empty() {
            continue;
        }

        scripts_by_table.insert(
            table_key(&form_state.profile_name, &form_state.table_name),
            form_state.table_scripts.clone(),
        );
    }

    scripts_by_table
}

fn build_table_entry(
    profile_name: &str,
    table_name: &str,
    dependencies: &[String],
    columns: &[(String, String)],
    scripts: &[FormTableScript],
) -> PickerEntry {
    let dependency_summary = if dependencies.is_empty() {
        "none".to_string()
    } else {
        dependencies.join(" ")
    };
    let column_names = columns
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<Vec<_>>();
    let column_types = columns
        .iter()
        .map(|(_, data_type)| data_type.clone())
        .collect::<Vec<_>>();
    let script_targets = scripts
        .iter()
        .map(|script| script.target_column.clone())
        .collect::<Vec<_>>();
    let script_descriptions = scripts
        .iter()
        .filter_map(|script| {
            let description = script.description.trim();
            (!description.is_empty()).then(|| description.to_string())
        })
        .collect::<Vec<_>>();
    let script_code = scripts
        .iter()
        .map(|script| script.script.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let script_dependencies = scripts
        .iter()
        .flat_map(|script| script.dependencies.iter().map(script_dependency_summary))
        .collect::<Vec<_>>();

    let mut preview_lines = vec![
        format!("profile {}", profile_name),
        format!("table   {}", table_name),
        format!("deps    {}", dependencies.len()),
        format!("columns {}", columns.len()),
        format!("scripts {}", scripts.len()),
        String::new(),
        "depends_on".to_string(),
    ];

    if dependencies.is_empty() {
        preview_lines.push("  none".to_string());
    } else {
        preview_lines.extend(
            dependencies
                .iter()
                .map(|dependency| format!("  {}", dependency)),
        );
    }

    preview_lines.push(String::new());
    preview_lines.push("columns".to_string());
    if columns.is_empty() {
        preview_lines.push("  none".to_string());
    } else {
        preview_lines.extend(
            columns
                .iter()
                .map(|(column_name, column_type)| format!("  {} : {}", column_name, column_type)),
        );
    }

    preview_lines.push(String::new());
    preview_lines.push("scripts".to_string());
    if scripts.is_empty() {
        preview_lines.push("  none".to_string());
    } else {
        preview_lines.extend(
            scripts.iter().map(|script| {
                format!("  {} : {}", script.target_column, script.target_column_type)
            }),
        );
    }

    PickerEntry::new(table_name, preview_lines).with_fields(vec![
        PickerField::new("kind", "table"),
        PickerField::new("profile", profile_name),
        PickerField::new("table", table_name),
        PickerField::new("dependency", dependency_summary),
        PickerField::new("column", column_names.join(" ")),
        PickerField::new("datatype", column_types.join(" ")),
        PickerField::new("script", script_targets.join(" ")),
        PickerField::new("description", script_descriptions.join(" ")),
        PickerField::new("code", script_code),
        PickerField::new("script_dependency", script_dependencies.join(" ")),
    ])
}

fn script_dependency_summary(
    dependency: &crate::pages::forms::scripts::FormScriptDependency,
) -> String {
    match &dependency.kind {
        FormScriptDependencyKind::ColumnAccess { column } => {
            format!("{}.{}", dependency.target_table, column)
        }
        FormScriptDependencyKind::RelatedAggregate {
            operation,
            column,
            via_table,
        } => match column {
            Some(column) => format!(
                "{}({}.{}) via {}",
                operation, dependency.target_table, column, via_table
            ),
            None => format!(
                "{}({}) via {}",
                operation, dependency.target_table, via_table
            ),
        },
        FormScriptDependencyKind::QuantityEffect { operation, column } => {
            format!("{}({}.{})", operation, dependency.target_table, column)
        }
        FormScriptDependencyKind::Unsupported { dependency_type } => {
            format!("unsupported {}", dependency_type)
        }
    }
}

fn find_selected_table_entry_source_index(
    picker: &PickerData,
    admin_state: &AdminState,
) -> Option<usize> {
    let table_name = admin_state
        .selected_table_index
        .and_then(|index| admin_state.current_tables.get(index))
        .map(|table| table.name.as_str())?;
    let profile_name = admin_state
        .selected_profile_index
        .and_then(|index| admin_state.profiles.get(index))
        .map(|profile| profile.as_str())?;

    picker.rows.entries().iter().position(|entry| {
        let mut kind = None;
        let mut profile = None;
        let mut table = None;

        for field in &entry.fields {
            match field.key.as_str() {
                "kind" => kind = Some(field.value.as_str()),
                "profile" => profile = Some(field.value.as_str()),
                "table" => table = Some(field.value.as_str()),
                _ => {}
            }
        }

        kind == Some("table") && profile == Some(profile_name) && table == Some(table_name)
    })
}

fn admin_object_table_entries_for_query(
    mode: &AdminObjectPickerState,
    query: &str,
) -> Vec<PickerEntry> {
    if query_has_explicit_profile_scope(query) {
        mode.table_entries.clone()
    } else {
        profile_table_entries(&mode.table_entries, &mode.profile_name)
    }
}

fn profile_table_entries(entries: &[PickerEntry], profile_name: &str) -> Vec<PickerEntry> {
    entries
        .iter()
        .filter(|entry| entry_profile_matches(entry, profile_name))
        .cloned()
        .collect()
}

fn entry_profile_matches(entry: &PickerEntry, profile_name: &str) -> bool {
    entry
        .fields
        .iter()
        .any(|field| field.key == "profile" && field.value == profile_name)
}

fn query_has_explicit_profile_scope(query: &str) -> bool {
    parse_picker_command_query_with_specs(
        query,
        &[PickerCommandSpec::new(
            "profile",
            PickerCommandArgument::Required,
        )],
    )
    .clauses()
    .iter()
    .any(|clause| clause.is_command(&["profile"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table_scope::TableScope;
    use common::proto::komp_ac::table_definition::ProfileTreeResponse;
    use common::proto::komp_ac::table_definition::profile_tree_response::{Dependency, Profile, Table};
    use common::proto::komp_ac::table_structure::{TableColumn, TableStructureResponse};
    use std::sync::Arc;

    fn build_app_state() -> AppState {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (change_password_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_validation_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let (import_tx, _) = tokio::sync::mpsc::channel(1);
        let mut app_state = AppState::new(
            login_tx,
            register_tx,
            change_password_tx,
            save_table_tx,
            save_logic_tx,
            save_validation_tx,
            save_form_tx,
            import_tx,
        )
        .expect("app state should build");

        app_state.profile_tree = ProfileTreeResponse {
            shared_profile_name: "__global".to_string(),
            profiles: vec![
                Profile {
                    name: "finance".to_string(),
                    tables: vec![
                        Table {
                            id: 1,
                            name: "invoice".to_string(),
                            depends_on: ["customer", "department"]
                                .into_iter()
                                .map(|table_name| Dependency {
                                    table_name: table_name.to_string(),
                                    column_name: table_name.to_string(),
                                })
                                .collect(),
                            row_display_columns: vec!["id".to_string()],
                            table_kind: "dynamic".to_string(),
                            global: false,
                            profile_name: "finance".to_string(),
                        },
                        Table {
                            id: 2,
                            name: "customer".to_string(),
                            depends_on: vec![],
                            row_display_columns: vec!["id".to_string()],
                            table_kind: "dynamic".to_string(),
                            global: false,
                            profile_name: "finance".to_string(),
                        },
                    ],
                },
                Profile {
                    name: "ops".to_string(),
                    tables: vec![Table {
                        id: 3,
                        name: "shipment".to_string(),
                        depends_on: vec![],
                        row_display_columns: vec!["id".to_string()],
                        table_kind: "dynamic".to_string(),
                        global: false,
                        profile_name: "ops".to_string(),
                    }],
                },
            ],
        };

        app_state.schema_cache.insert(
            "finance.invoice".to_string(),
            Arc::new(TableStructureResponse {
                columns: vec![
                    TableColumn {
                        column_id: 1,
                        name: "id".to_string(),
                        data_type: "int8".to_string(),
                        is_primary_key: true,
                        ..TableColumn::default()
                    },
                    TableColumn {
                        column_id: 2,
                        name: "amount".to_string(),
                        data_type: "numeric".to_string(),
                        ..TableColumn::default()
                    },
                ],
                ..TableStructureResponse::default()
            }),
        );

        app_state
    }

    #[test]
    fn admin_picker_includes_profile_table_dependency_and_column_entries() {
        let app_state = build_app_state();
        let admin_state = AdminState {
            selected_profile_index: Some(0),
            selected_table_index: Some(0),
            ..AdminState::default()
        };

        let picker = build_admin_picker(&app_state, &admin_state);

        assert_eq!(picker.title.as_deref(), Some("admin objects"));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|f| f.key == "profile" && f.value == "finance")
        }));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|f| f.key == "table" && f.value == "invoice")
        }));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|f| f.key == "dependency" && f.value.contains("customer"))
        }));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|f| f.key == "column" && f.value.contains("amount"))
        }));
    }

    #[test]
    fn profile_catalog_picker_preserves_global_table_ownership() {
        let app_state = build_app_state();
        let catalog = TableCatalog {
            scope: TableScope::from_path_component("finance"),
            tables: vec![
                Table {
                    id: 1,
                    name: "invoice".to_string(),
                    global: false,
                    profile_name: "finance".to_string(),
                    ..Table::default()
                },
                Table {
                    id: 4,
                    name: "currency".to_string(),
                    global: true,
                    profile_name: "__global".to_string(),
                    ..Table::default()
                },
            ],
        };

        let picker = build_admin_picker_for_catalog(&app_state, &catalog, None, &[]);

        let currency = picker
            .rows
            .entries()
            .iter()
            .find(|entry| {
                entry
                    .fields
                    .iter()
                    .any(|field| field.key == "table" && field.value == "currency")
            })
            .expect("global table should remain visible in the profile catalog picker");
        assert!(currency.fields.iter().any(|field| {
            field.key == "profile" && field.value == "__global"
        }));
        assert!(picker.rows.entries().iter().any(|entry| {
            entry.fields.iter().any(|field| {
                field.key == "profile" && field.value == "finance"
            })
        }));
    }

    #[test]
    fn profile_object_picker_contains_only_the_server_scoped_profile() {
        let app_state = build_app_state();

        let picker =
            build_admin_picker_for_profile(&app_state, "finance", Some("invoice"), &[]);

        assert!(picker.rows.entries().iter().all(|entry| {
            entry
                .fields
                .iter()
                .any(|field| field.key == "profile" && field.value == "finance")
        }));
        assert!(!picker.rows.entries().iter().any(|entry| {
            entry
                .fields
                .iter()
                .any(|field| field.key == "table" && field.value == "shipment")
        }));
        assert!(picker.admin_object_mode_ref().is_some_and(|mode| {
            mode.table_entries.iter().all(|entry| {
                entry
                    .fields
                    .iter()
                    .any(|field| field.key == "profile" && field.value == "finance")
            })
        }));
    }
}
