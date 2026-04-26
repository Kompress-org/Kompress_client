// src/pages/admin/admin/loader.rs
use anyhow::{Context, Result};

use crate::pages::admin::admin::state::AdminTableEntry;
use crate::pages::admin::{AdminFocus, AdminState};
use crate::services::grpc_client::GrpcClient;
use crate::services::ui_service::UiService;
use crate::state::app::state::AppState;
use tracing::warn;

/// Refresh admin data and ensure focus and selections are valid.
pub async fn refresh_admin_state(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    admin_state: &mut AdminState,
) -> Result<()> {
    // Fetch latest profile tree
    let refreshed_tree = grpc_client
        .get_profile_tree()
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
