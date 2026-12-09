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
use common::proto::kompress::search::{ColumnConstraint, MatchMode, search_response::Hit};
use common::proto::kompress::table_definition::profile_tree_response::Profile;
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
    build_admin_picker_from_profiles(app_state, admin_state, &app_state.profile_tree.profiles)
}

fn build_table_entries(
    app_state: &AppState,
    admin_state: &AdminState,
    profiles: &[Profile],
) -> Vec<PickerEntry> {
    let cached_columns = collect_cached_columns(app_state, admin_state);
    let cached_scripts = collect_cached_scripts(app_state);

    let mut entries = Vec::new();

    for profile in profiles {
        let mut tables = profile.tables.iter().collect::<Vec<_>>();
        tables.sort_by_key(|table| crate::table_scope::is_system_table(table));
        for table in tables {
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

    entries
}

fn build_admin_picker_from_profiles(
    app_state: &AppState,
    admin_state: &AdminState,
    profiles: &[Profile],
) -> PickerData {
    let entries = build_table_entries(app_state, admin_state, profiles);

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
        tables: visible_tables(app_state, &catalog.tables),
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

fn visible_tables(
    app_state: &AppState,
    tables: &[common::proto::kompress::table_definition::profile_tree_response::Table],
) -> Vec<common::proto::kompress::table_definition::profile_tree_response::Table> {
    tables
        .iter()
        .filter(|table| {
            app_state.ui.show_system_tables || !crate::table_scope::is_locked_system_table(table)
        })
        .cloned()
        .collect()
}

/// The table rows of the admin picker for `catalog`, with the columns and scripts cached so far.
fn catalog_table_entries(app_state: &AppState, catalog: &TableCatalog) -> Vec<PickerEntry> {
    let profiles = vec![Profile {
        name: catalog.scope.profile_name().to_string(),
        tables: visible_tables(app_state, &catalog.tables),
    }];
    build_table_entries(app_state, &AdminState::default(), &profiles)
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

include!("object/search.rs");
include!("object/catalog.rs");
#[cfg(test)]
include!("object_tests.rs");
