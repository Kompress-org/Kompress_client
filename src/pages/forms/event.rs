use crate::pages::forms::logic::{self, AsyncFormSaveResult, FormOutcome, SaveOutcome};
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

pub fn schedule_save_form(
    app_state: &mut AppState,
    grpc_client: &mut crate::services::grpc_client::GrpcClient,
    path: &str,
) {
    let request = match logic::build_save_request(app_state, path) {
        Ok(Some(request)) => request,
        Ok(None) => return,
        Err(e) => {
            app_state.interaction.command_message = format!("Save failed: {}", e);
            return;
        }
    };

    if let Some(form_state) = app_state.form_state_for_path(path) {
        form_state.invalidate_pending_computed_recompute();
    }
    crate::pages::forms::runtime::clear_debounced_local_recompute(app_state, path);

    let sender = app_state.interaction.save_form_result_sender.clone();
    let mut grpc_client = grpc_client.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let result = logic::execute_save_request(request, &mut grpc_client).await;
        let _ = sender.send(result).await;
    });
}

pub fn apply_async_save_result(app_state: &mut AppState, result: AsyncFormSaveResult) {
    if let Some(form_state) = app_state.form_state_for_path(&result.path) {
        let unchanged_since_save = form_state.edit_version == result.edit_version;

        if unchanged_since_save {
            form_state.id = result.id;
            form_state.total_count = result.total_count;
            form_state.current_position = result.current_position;
            form_state.values = result.values;
            form_state.related_row_cache = result.related_row_cache;
            form_state.table_column_types = result.table_column_types;
            form_state.has_unsaved_changes = false;
        } else if let SaveOutcome::CreatedNew(id) = result.outcome {
            if form_state.id == 0 {
                form_state.id = id;
                form_state.total_count = form_state.total_count.max(result.total_count);
                form_state.current_position = result.current_position;
            }
        }
    }

    app_state.interaction.command_message = match result.outcome {
        SaveOutcome::NoChange => "No changes to save.".to_string(),
        SaveOutcome::UpdatedExisting => "Entry updated.".to_string(),
        SaveOutcome::CreatedNew(_) => "New entry created.".to_string(),
    };
}
