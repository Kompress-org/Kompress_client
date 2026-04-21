// src/pages/forms/event.rs

use crate::pages::forms::logic::{self, FormOutcome, SaveOutcome};
use crate::state::app::state::AppState;
use anyhow::Result;

pub async fn save_form(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut crate::services::grpc_client::GrpcClient,
) -> Result<()> {
    match logic::handle_save_signal(app_state, path, grpc_client).await? {
        FormOutcome::Saved(outcome) => {
            app_state.interaction.command_message = match outcome {
                SaveOutcome::NoChange => "No changes to save.".to_string(),
                SaveOutcome::UpdatedExisting => "Entry updated.".to_string(),
                SaveOutcome::CreatedNew(_) => "New entry created.".to_string(),
            };
            Ok(())
        }
        FormOutcome::Reverted(msg) => {
            app_state.interaction.command_message = msg;
            Ok(())
        }
        FormOutcome::InputUpdated => {
            app_state.interaction.command_message = "Input updated.".into();
            Ok(())
        }
        FormOutcome::None => Ok(()),
    }
}

pub async fn revert_form(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut crate::services::grpc_client::GrpcClient,
) -> Result<()> {
    match logic::handle_revert_signal(app_state, path, grpc_client).await? {
        FormOutcome::Reverted(msg) => {
            app_state.interaction.command_message = msg;
            Ok(())
        }
        _ => {
            app_state.interaction.command_message = "Nothing reverted.".to_string();
            Ok(())
        }
    }
}
