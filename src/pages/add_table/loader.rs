use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::Result;

pub async fn refresh_active_add_table_relations(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    router: &mut Router,
    command_message: &mut String,
) -> Result<bool> {
    let Page::AddTable(page) = &mut router.current else {
        return Ok(false);
    };

    if page.state.creating_new_profile {
        if page.state.relations_loaded_for_profile.is_none() {
            page.state.links.clear();
            page.state.relations_loaded_for_profile = Some(String::new());
            page.sync_editor_from_state();
            return Ok(true);
        }
        return Ok(false);
    }

    let profile_name = page.state.profile_name.clone();
    if page.state.relations_loaded_for_profile.as_deref() == Some(profile_name.as_str()) {
        return Ok(false);
    }

    if !app_state
        .profile_tree
        .profiles
        .iter()
        .any(|profile| profile.name == profile_name)
    {
        match grpc_client.get_profile_tree().await {
            Ok(profile_tree) => app_state.profile_tree = profile_tree,
            Err(error) => {
                *command_message = format!(
                    "Failed to load relation options for profile '{}': {}",
                    profile_name, error
                );
                return Ok(false);
            }
        }
    }

    let Some(profile) = app_state
        .profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
    else {
        *command_message = format!("Profile '{}' was not found", profile_name);
        page.state.relations_loaded_for_profile = Some(profile_name);
        page.sync_editor_from_state();
        return Ok(true);
    };

    let table_names = profile
        .tables
        .iter()
        .map(|table| table.name.clone())
        .collect::<Vec<_>>();

    page.state.set_available_relation_tables(table_names);
    page.state.relations_loaded_for_profile = Some(profile_name);
    page.sync_editor_from_state();
    Ok(true)
}
