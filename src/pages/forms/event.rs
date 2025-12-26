// src/pages/forms/event.rs

use anyhow::Result;
use crate::{
    state::app::state::AppState,
};
use crate::modes::event::EventOutcome;
use crate::pages::forms::logic::{self, FormOutcome, SaveOutcome};


pub async fn save_form(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut crate::services::grpc_client::GrpcClient,
) -> Result<EventOutcome> {
    match logic::handle_save_signal(app_state, path, grpc_client).await? {
        FormOutcome::Saved(outcome) => {
            let message = match outcome {
                SaveOutcome::NoChange => "No changes to save.".to_string(),
                SaveOutcome::UpdatedExisting => "Entry updated.".to_string(),
                SaveOutcome::CreatedNew(_) => "New entry created.".to_string(),
            };
            Ok(EventOutcome::DataSaved(outcome, message))
        }
        FormOutcome::Reverted(msg) => Ok(EventOutcome::Ok(msg)),
        FormOutcome::InputUpdated => Ok(EventOutcome::Ok("Input updated.".into())),
        FormOutcome::None => Ok(EventOutcome::Ok(String::new())),
    }
}

pub async fn revert_form(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut crate::services::grpc_client::GrpcClient,
) -> Result<EventOutcome> {
    match logic::handle_revert_signal(app_state, path, grpc_client).await? {
        FormOutcome::Reverted(msg) => Ok(EventOutcome::Ok(msg)),
        _ => Ok(EventOutcome::Ok("Nothing reverted.".to_string())),
    }
}
