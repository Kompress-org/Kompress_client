//! Admin object picker with filtering scopes.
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

use crate::pages::admin::admin::state::{AdminState, AdminTableEntry};
use crate::pages::forms::scripts::{FormScriptDependencyKind, FormTableScript};
use crate::picker::{PickerData, PickerEntry, PickerField, PickerScope};
use crate::state::app::state::AppState;
use crate::utils::columns::is_system_column;
use std::collections::HashMap;

pub fn build_admin_picker(app_state: &AppState, admin_state: &AdminState) -> PickerData {
    let cached_columns = collect_cached_columns(app_state, admin_state);
    let cached_scripts = collect_cached_scripts(app_state);

    let mut entries = Vec::new();

    for profile in &app_state.profile_tree.profiles {
        for table in &profile.tables {
            let key = table_key(&profile.name, &table.name);
            let columns = cached_columns.get(&key).cloned().unwrap_or_default();
            let scripts = cached_scripts.get(&key).cloned().unwrap_or_default();

            entries.push(build_table_entry(
                &profile.name,
                &table.name,
                &table.depends_on,
                &columns,
                &scripts,
            ));
        }
    }

    let mut picker = PickerData::with_entries(entries);
    picker.title = Some("admin objects".to_string());
    picker.query_placeholder =
        "search tables or use %profile, %table, %dependency, %column, %script".to_string();
    picker.empty_preview = "No admin objects match this query.".to_string();
    picker.set_scopes(vec![
        PickerScope::new("profile", "Profile", vec!["profile".to_string()])
            .with_completion_key("profile"),
        PickerScope::new("table", "Table", vec!["table".to_string()]).with_completion_key("table"),
        PickerScope::new("dependency", "Dependency", vec!["dependency".to_string()])
            .with_aliases(["dep"])
            .with_completion_key("dependency"),
        PickerScope::new("column", "Column", vec!["column".to_string()])
            .with_aliases(["col"])
            .with_completion_key("column"),
        PickerScope::new(
            "script",
            "Script",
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

    build_admin_picker(app_state, &admin_state)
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
        .and_then(|index| app_state.profile_tree.profiles.get(index))
        .map(|profile| profile.name.clone())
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
        FormScriptDependencyKind::IndexedAccess { column, index } => {
            format!("{}.{}[{}]", dependency.target_table, column, index)
        }
        FormScriptDependencyKind::SqlQuery { query_fragment } => {
            format!("sql {}", query_fragment)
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

    picker.source_entries.iter().position(|entry| {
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

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::table_definition::profile_tree_response::{Profile, Table};
    use common::proto::komp_ac::table_definition::ProfileTreeResponse;
    use common::proto::komp_ac::table_structure::{TableColumn, TableStructureResponse};
    use std::sync::Arc;

    fn build_app_state() -> AppState {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_validation_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let mut app_state = AppState::new(
            login_tx,
            register_tx,
            save_table_tx,
            save_logic_tx,
            save_validation_tx,
            save_form_tx,
        )
        .expect("app state should build");

        app_state.profile_tree = ProfileTreeResponse {
            profiles: vec![Profile {
                name: "finance".to_string(),
                tables: vec![
                    Table {
                        id: 1,
                        name: "invoice".to_string(),
                        depends_on: vec!["customer".to_string(), "department".to_string()],
                    },
                    Table {
                        id: 2,
                        name: "customer".to_string(),
                        depends_on: vec![],
                    },
                ],
            }],
        };

        app_state.schema_cache.insert(
            "finance.invoice".to_string(),
            Arc::new(TableStructureResponse {
                columns: vec![
                    TableColumn {
                        name: "id".to_string(),
                        data_type: "int8".to_string(),
                        is_primary_key: true,
                        ..TableColumn::default()
                    },
                    TableColumn {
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
        assert!(picker
            .source_entries
            .iter()
            .any(|entry| entry.label == "finance"));
        assert!(picker
            .source_entries
            .iter()
            .any(|entry| entry.label == "invoice"));
        assert!(picker
            .source_entries
            .iter()
            .any(|entry| entry.label == "invoice -> customer"));
        assert!(picker
            .source_entries
            .iter()
            .any(|entry| entry.label == "invoice.amount"));
    }
}
