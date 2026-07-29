use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::Result;

/// Keeps the active Add Table page in sync with the server: it loads the list
/// of existing profile names (for Profile-name suggestions) and the link
/// targets for whichever profile the table will belong to.
///
/// The "effective" profile name drives relations — that is the profile typed
/// into the Profile-name field when creating a table for a new/other profile,
/// or the pre-selected profile otherwise. Picking an existing profile loads
/// its tables exactly as if it had been selected on the admin page.
pub async fn refresh_active_add_table_relations(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    router: &mut Router,
    command_message: &mut String,
) -> Result<bool> {
    let Page::AddTable(page) = &mut router.current else {
        return Ok(false);
    };

    // Read the live editor state without disturbing what the user is typing.
    let (profiles_loaded, effective_profile, relations_loaded_for) = {
        let data = page.editor.data_provider();
        (
            data.profiles_loaded,
            data.effective_profile_name(),
            data.relations_loaded_for_profile.clone(),
        )
    };

    let needs_profiles = !profiles_loaded;
    let needs_relations = relations_loaded_for.as_deref() != Some(effective_profile.as_str());
    if !needs_profiles && !needs_relations {
        return Ok(false);
    }

    // On first load, pull a fresh profile tree for both suggestions and links.
    if needs_profiles {
        match grpc_client.get_profile_tree().await {
            Ok(profile_tree) => app_state.profile_tree = profile_tree,
            Err(error) => {
                *command_message = format!("Failed to load profiles: {}", error);
                return Ok(false);
            }
        }
    }

    // Pull the latest editor input into `state` before mutating it, so the
    // sync back at the end does not clobber what the user is typing.
    page.sync_from_editor();

    if needs_profiles {
        page.state.available_profiles = app_state
            .profile_tree
            .profiles
            .iter()
            .map(|profile| profile.name.clone())
            .collect();
        page.state.profiles_loaded = true;
    }

    if needs_relations {
        match app_state
            .profile_tree
            .profiles
            .iter()
            .find(|profile| profile.name == effective_profile)
        {
            // Existing profile: its tables become available link targets,
            // and their names are reserved against duplicate table creation.
            Some(profile) => {
                let table_names = profile
                    .tables
                    .iter()
                    .map(|table| table.name.clone())
                    .collect::<Vec<_>>();
                let relation_columns = grpc_client
                    .get_profile_details(effective_profile.clone())
                    .await?
                    .tables
                    .into_iter()
                    .map(|table| {
                        (
                            table.name,
                            table
                                .columns
                                .into_iter()
                                .map(|column| column.name)
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect();
                page.state.existing_profile_tables = table_names.clone();
                page.state.relation_columns = relation_columns;
                page.state.set_available_relation_tables(table_names);
            }
            // Brand-new (or not-yet-typed) profile: nothing to link to.
            None => {
                page.state.existing_profile_tables.clear();
                page.state.links.clear();
                page.state.relation_columns.clear();
            }
        }
        page.state.relations_loaded_for_profile = Some(effective_profile);
    }

    page.sync_editor_from_state();
    Ok(true)
}
