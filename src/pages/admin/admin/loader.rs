// src/pages/admin/admin/loader.rs
use anyhow::{Context, Result};

use crate::pages::admin::admin::state::AdminTableEntry;
use crate::pages::admin::{AdminFocus, AdminState};
use crate::picker::PickerData;
use crate::services::grpc_client::GrpcClient;
use crate::services::ui_service::UiService;
use crate::state::app::state::AppState;
use crate::table_scope::TableScope;
use std::sync::Arc;
use tracing::warn;

/// Refresh admin data and ensure focus and selections are valid.
pub async fn refresh_admin_state(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    admin_state: &mut AdminState,
) -> Result<()> {
    // Fetch latest profile tree
    let refreshed_tree = crate::table_scope::load_profile_tree(grpc_client)
        .await
        .context("Failed to refresh profile tree for Admin panel")?;
    app_state.profile_tree = refreshed_tree;

    // Populate profile names for AdminState's list
    let profile_names = app_state
        .profile_tree
        .profiles
        .iter()
        .map(|p| p.name.clone())
        .collect::<Vec<_>>();
    admin_state.set_profiles(profile_names);

    if admin_state.selected_profile_index.is_none()
        && let Some(selected_profile) = app_state.selected_profile.as_deref()
        && let Some(selected_index) = admin_state
            .profiles
            .iter()
            .position(|profile| profile.as_str() == selected_profile)
    {
        admin_state.selected_profile_index = Some(selected_index);
        admin_state.profile_list_state.select(Some(selected_index));
    }

    let current_tables = admin_state
        .selected_profile_index
        .and_then(|profile_index| app_state.profile_tree.profiles.get(profile_index))
        .map(|profile| {
            profile
                .tables
                .iter()
                .map(|table| AdminTableEntry {
                    id: table.id,
                    name: table.name.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    admin_state.set_current_tables(current_tables);

    let selected_profile_name = admin_state
        .selected_profile_index
        .and_then(|profile_index| app_state.profile_tree.profiles.get(profile_index))
        .map(|profile| profile.name.clone());
    let selected_table = admin_state
        .selected_table_index
        .and_then(|table_index| admin_state.current_tables.get(table_index))
        .cloned();

    if let (Some(profile_name), Some(table)) = (selected_profile_name, selected_table) {
        if admin_state.current_columns_table_id != Some(table.id)
            || admin_state.current_columns.is_empty()
        {
            match UiService::fetch_columns_for_table(grpc_client, &profile_name, &table.name).await
            {
                Ok(columns) => admin_state.set_current_columns(table.id, columns),
                Err(error) => {
                    warn!(
                        "Failed to load columns for admin selection {}.{}: {}",
                        profile_name, table.name, error
                    );
                    admin_state.clear_current_columns();
                }
            }
        }
    } else {
        admin_state.clear_current_columns();
    }

    // Ensure a sane focus
    if admin_state.current_focus == AdminFocus::default()
        || !matches!(
            admin_state.current_focus,
            AdminFocus::InsideProfilesList
                | AdminFocus::Tables
                | AdminFocus::InsideTablesList
                | AdminFocus::ColumnsPane
                | AdminFocus::InsideColumnsList
                | AdminFocus::Button1
                | AdminFocus::Button2
                | AdminFocus::Button3
                | AdminFocus::Button4
                | AdminFocus::Button5
                | AdminFocus::Button6
                | AdminFocus::Button7
                | AdminFocus::ProfilesPane
        )
    {
        admin_state.current_focus = AdminFocus::ProfilesPane;
    }

    // Ensure a selection exists when profiles are present
    if admin_state.profile_list_state.selected().is_none()
        && !app_state.profile_tree.profiles.is_empty()
    {
        admin_state.profile_list_state.select(Some(0));
    }

    Ok(())
}

pub async fn build_admin_picker_with_server_data(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    admin_state: &mut AdminState,
) -> Result<PickerData> {
    refresh_admin_state(grpc_client, app_state, admin_state).await?;
    hydrate_picker_schema_cache(grpc_client, app_state).await;
    Ok(crate::picker::object::build_admin_picker(
        app_state,
        admin_state,
    ))
}

pub async fn build_object_picker_with_server_data(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    scope: TableScope,
    selected_table_name: Option<&str>,
    current_columns: Vec<String>,
) -> Result<PickerData> {
    let catalog = grpc_client
        .get_table_catalog(
            scope.catalog_profile_name(&app_state.profile_tree.shared_profile_name),
        )
        .await
        .and_then(crate::table_scope::validate_catalog)
        .context("Failed to load table catalog for picker")?;
    let table_names = catalog
        .tables
        .iter()
        .map(|table| table.name.clone())
        .collect();
    app_state.set_table_catalog(scope.clone(), catalog.tables);
    hydrate_one_profile_schema_cache(
        grpc_client,
        app_state,
        scope.profile_name(),
        table_names,
    )
    .await;
    Ok(crate::picker::object::build_admin_picker_for_catalog(
        app_state,
        app_state
            .table_catalog
            .as_ref()
            .expect("the picker table catalog was just cached"),
        selected_table_name,
        &current_columns,
    ))
}

async fn hydrate_picker_schema_cache(grpc_client: &mut GrpcClient, app_state: &mut AppState) {
    let profiles = app_state
        .profile_tree
        .profiles
        .iter()
        .map(|profile| {
            (
                profile.name.clone(),
                profile
                    .tables
                    .iter()
                    .map(|table| table.name.clone())
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>();

    for (profile_name, table_names) in profiles {
        hydrate_one_profile_schema_cache(grpc_client, app_state, &profile_name, table_names).await;
    }
}

async fn hydrate_one_profile_schema_cache(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    profile_name: &str,
    table_names: Vec<String>,
) {
    if table_names.is_empty() {
        return;
    }

    match grpc_client
        .get_table_structures(profile_name.to_string(), table_names.clone())
        .await
    {
        Ok(response) => {
            for (table_name, structure) in response.table_structures {
                let cache_key = format!("{}.{}", profile_name, table_name);
                app_state
                    .schema_cache
                    .insert(cache_key, Arc::new(structure));
            }
        }
        Err(error) => {
            warn!(
                "Failed to hydrate picker schema cache for profile '{}': {}",
                profile_name, error
            );
            for table_name in table_names {
                match grpc_client
                    .get_table_structure(profile_name.to_string(), table_name.clone())
                    .await
                {
                    Ok(structure) => {
                        let cache_key = format!("{}.{}", profile_name, table_name);
                        app_state
                            .schema_cache
                            .insert(cache_key, Arc::new(structure));
                    }
                    Err(error) => {
                        warn!(
                            "Failed to hydrate picker schema cache for {}.{}: {}",
                            profile_name, table_name, error
                        );
                    }
                }
            }
        }
    }
}
