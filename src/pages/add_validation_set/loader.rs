use crate::focus_manager::Focusable;
use crate::interaction::orchestrator::logic::InputOrchestrator;
use anyhow::Result;
use tracing::{error, info};

use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

pub async fn refresh_active_validation_set_rules(
    app_state: &mut AppState,
    orchestrator: &mut InputOrchestrator<'_>,
    router: &mut Router,
    grpc_client: &mut GrpcClient,
    command_message: &mut String,
) -> Result<bool> {
    let Page::AddValidationSet(page) = &mut router.current else {
        return Ok(false);
    };

    let mut needs_redraw = false;

    if let Some(draft) = app_state.pending_validation_set_draft.take() {
        if draft.profile_name == page.state.profile_name {
            page.state = draft;
            page.new_set_draft_active = true;
            page.sync_editor_from_state();
            orchestrator.apply_focus_intent(crate::focus_manager::FocusIntent::RegisterPage(
                page.focus_targets(),
            ));
            needs_redraw = true;
        } else {
            app_state.pending_validation_set_draft = Some(draft);
        }
    }

    let profile_name = page.editor.data_provider().profile_name.clone();

    if page.editor.data_provider().needs_reusable_rules_fetch() {
        info!("Fetching reusable validation rules for {}", profile_name);

        match grpc_client
            .list_validation_rules(profile_name.clone())
            .await
        {
            Ok(response) => {
                let rules = response.rules;
                page.state.set_reusable_rules(rules.clone());
                page.editor.data_provider_mut().set_reusable_rules(rules);
                page.set_library_loaded();
                needs_redraw = true;
            }
            Err(error) => {
                error!(
                    "Error fetching reusable validation rules for {}: {}",
                    profile_name, error
                );
                *command_message = format!("Error fetching reusable validation rules: {}", error);
                needs_redraw = true;
            }
        }
    }

    if page.editor.data_provider().needs_validation_sets_fetch() {
        info!("Fetching validation sets for {}", profile_name);

        match grpc_client.list_validation_sets(profile_name.clone()).await {
            Ok(response) => {
                let sets = response.sets;
                page.state.set_validation_sets(sets.clone());
                page.editor.data_provider_mut().set_validation_sets(sets);
                page.set_library_loaded();
                needs_redraw = true;
            }
            Err(error) => {
                error!(
                    "Error fetching validation sets for {}: {}",
                    profile_name, error
                );
                *command_message = format!("Error fetching validation sets: {}", error);
                needs_redraw = true;
            }
        }
    }

    Ok(needs_redraw)
}
