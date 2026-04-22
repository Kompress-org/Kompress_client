// src/pages/admin/main/loader.rs
use anyhow::{Context, Result};

use crate::config::storage::persist_selected_profile_for_auth;
use crate::pages::admin::main::NonAdminState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

/// Refresh non-admin data and ensure focus and selections are valid.
pub async fn refresh_non_admin_state(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    non_admin_state: &mut NonAdminState,
) -> Result<()> {
    // Fetch latest profile tree
    let refreshed_tree = grpc_client
        .get_profile_tree()
        .await
        .context("Failed to refresh profile tree for NonAdmin panel")?;
    app_state.profile_tree = refreshed_tree;

    // Populate profile names for NonAdminState's list
    let profile_names = app_state
        .profile_tree
        .profiles
        .iter()
        .map(|p| p.name.clone())
        .collect::<Vec<_>>();
    non_admin_state.set_profiles(profile_names);

    if let Some(selected_profile) = app_state.selected_profile.as_ref() {
        if let Some(selected_index) = non_admin_state
            .profiles
            .iter()
            .position(|profile| profile == selected_profile)
        {
            non_admin_state.selected_profile_index = Some(selected_index);
            non_admin_state
                .profile_list_state
                .select(Some(selected_index));
        } else {
            app_state.selected_profile = None;
            non_admin_state.selected_profile_index = None;
            if let Err(e) = persist_selected_profile_for_auth(&app_state.auth_state, None) {
                tracing::error!("Failed to clear stale selected profile: {}", e);
            }
        }
    }

    // Ensure a selection exists when profiles are present
    if non_admin_state.profile_list_state.selected().is_none()
        && !app_state.profile_tree.profiles.is_empty()
    {
        non_admin_state.profile_list_state.select(Some(0));
    }

    Ok(())
}
