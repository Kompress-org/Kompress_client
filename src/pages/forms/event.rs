use crate::pages::forms::logic::{self, AsyncFormSaveResult, FormOutcome, SaveOutcome};
use crate::state::app::state::AppState;
use anyhow::Result;

fn saved_message(outcome: SaveOutcome, profile: &str, waiting_amounts: u64) -> String {
    match outcome {
        SaveOutcome::NoChange => crate::tr!("status-no-changes"),
        _ if waiting_amounts > 0 => crate::tr!("status-saved-waiting", "count" => waiting_amounts,
            "command" => format!(":{}", crate::pages::healthcheck::command(profile))),
        SaveOutcome::UpdatedExisting => crate::tr!("status-entry-updated"),
        SaveOutcome::CreatedNew(_) => crate::tr!("status-entry-created"),
    }
}

pub async fn save_form(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut crate::services::grpc_client::GrpcClient,
) -> Result<()> {
    match logic::handle_save_signal(app_state, path, grpc_client).await? {
        FormOutcome::Saved(result) => {
            let message = saved_message(result.outcome, &result.profile_name, result.waiting_amounts);
            app_state
                .preview
                .invalidate(result.previous_journal_id.map(|journal_id| {
                    crate::pages::ledger::preview::target(&result.profile_name, journal_id)
                }));
            app_state
                .preview
                .invalidate(result.journal_id.map(|journal_id| {
                    crate::pages::ledger::preview::target(result.profile_name, journal_id)
                }));
            app_state.interaction.command_message = message;
            Ok(())
        }
        FormOutcome::Reverted(msg) => {
            app_state.interaction.command_message = msg;
            Ok(())
        }
        FormOutcome::InputUpdated => {
            app_state.interaction.command_message = crate::tr!("status-input-updated");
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
            app_state.interaction.command_message = crate::tr!("status-nothing-reverted");
            Ok(())
        }
    }
}

pub fn schedule_save_form(
    app_state: &mut AppState,
    grpc_client: &mut crate::services::grpc_client::GrpcClient,
    path: &str,
    action_ticket: tui_pages::ActionTicket,
) -> tui_pages::ActionExecution {
    let request = match logic::build_save_request(app_state, path) {
        Ok(Some(request)) => request,
        Ok(None) => return tui_pages::ActionExecution::Completed,
        Err(e) => {
            app_state.interaction.command_message =
                crate::tr!("status-save-failed", "error" => e.to_string());
            return tui_pages::ActionExecution::Failed;
        }
    };

    let editor_instance = request.editor_instance.clone();
    if let Some(form_state) = app_state
        .editor_for_instance(&editor_instance)
        .map(|editor| editor.data_provider_mut())
    {
        form_state.confirm_versioned_update = false;
        form_state.confirmed_affected_profiles.clear();
        form_state.invalidate_pending_computed_recompute();
    }
    crate::pages::forms::runtime::clear_debounced_local_recompute(app_state, path);

    let sender = app_state.interaction.save_form_result_sender.clone();
    let mut grpc_client = grpc_client.clone();
    let failure_editor_instance = request.editor_instance.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let result = logic::execute_save_request(request, &mut grpc_client)
            .await
            .map_err(|error| logic::AsyncFormSaveFailure {
                editor_instance: failure_editor_instance,
                error,
            });
        let _ = sender
            .send(logic::AsyncFormSaveCompletion {
                action_ticket,
                outcome: result,
            })
            .await;
    });
    tui_pages::ActionExecution::Pending(action_ticket)
}

pub fn apply_async_save_result(app_state: &mut AppState, result: AsyncFormSaveResult) {
    app_state.preview.invalidate(
        result.previous_journal_id.map(|journal_id| {
            crate::pages::ledger::preview::target(&result.profile_name, journal_id)
        }),
    );
    app_state
        .preview
        .invalidate(result.journal_id.map(|journal_id| {
            crate::pages::ledger::preview::target(result.profile_name.clone(), journal_id)
        }));

    if let Some(form_state) = app_state
        .editor_for_instance(&result.editor_instance)
        .map(|editor| editor.data_provider_mut())
    {
        let unchanged_since_save = form_state.edit_version == result.edit_version;
        if matches!(result.outcome, SaveOutcome::CreatedNew(_)) {
            form_state.pending_post_operation = None;
        }

        if unchanged_since_save {
            form_state.journal_id = result.journal_id;
            form_state.id = result.id;
            form_state.row_revision = result.row_revision;
            form_state.total_count = result.total_count;
            form_state.current_position = result.current_position;
            form_state.reload_warning = result.reload_warning.clone();
            form_state.field_state_labels = result.field_state_labels.clone();
            form_state.values = result.values;
            form_state.stored_row_data = result.stored_row_data;
            form_state.hidden_linked_values.clear();
            form_state.related_row_cache = result.related_row_cache;
            form_state.invalidate_pending_computed_recompute();
            form_state.value_overrides = result.value_overrides;
            form_state.script_dependency_cache = result.script_dependency_cache;
            form_state.link_display_map = result.link_display_map;
            form_state.resolved_links = result.resolved_links;
            form_state.pending_manual_dates.clear();
            form_state.accepted_rate_dates = result.accepted_rate_dates;
            form_state.conversion_proofs = result.conversion_proofs;
            form_state.changed_rates = result.changed_rates;
            form_state.conversion_previews.clear();
            form_state.conversion_preview_display.clear();
            form_state.conversion_preview_pending = true;
            form_state.table_column_types = result.table_column_types;
            form_state.sync_baseline();
        } else if let SaveOutcome::CreatedNew(id) = result.outcome {
            if form_state.id == 0 {
                form_state.journal_id = result.journal_id;
                form_state.stored_row_data = result.stored_row_data;
                form_state.hidden_linked_values.clear();
                form_state.id = id;
                form_state.row_revision = result.row_revision;
                form_state.total_count = form_state.total_count.max(result.total_count);
                form_state.current_position = result.current_position;
                form_state.update_saved_baseline(result.values, &result.value_overrides);
            }
        } else if matches!(result.outcome, SaveOutcome::UpdatedExisting)
            && form_state.id == result.id
        {
            form_state.journal_id = result.journal_id;
            form_state.row_revision = result.row_revision;
            form_state.changed_rates = result.changed_rates;
            form_state.stored_row_data = result.stored_row_data;
            form_state.hidden_linked_values.clear();
            form_state.update_saved_baseline(result.values, &result.value_overrides);
        }
    }
    for key in &result.draft_keys {
        app_state.form_drafts.remove(key);
    }
    app_state.clear_form_draft(&result.path, result.current_position, result.id);

    let message = saved_message(result.outcome, &result.profile_name, logic::waiting_amounts(&result.affected_records));
    super::runtime::invalidate_records(app_state, &result.profile_name, result.affected_records, Some(&result.editor_instance));
    app_state.interaction.command_message = result.reload_warning.unwrap_or(message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_says_how_many_amounts_wait_and_how_to_show_them() {
        assert_eq!(saved_message(SaveOutcome::UpdatedExisting, "books", 0), crate::tr!("status-entry-updated"));
        assert_eq!(saved_message(SaveOutcome::CreatedNew(7), "books", 0), crate::tr!("status-entry-created"));
        for outcome in [SaveOutcome::UpdatedExisting, SaveOutcome::CreatedNew(7)] {
            let message = saved_message(outcome, "books", 2);
            assert!(message.contains('2'));
            assert!(message.contains(":healthcheck \"books\""));
        }
    }
}
