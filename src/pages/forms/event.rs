use crate::pages::forms::logic::{self, AsyncFormSaveResult, FormOutcome, SaveOutcome};
use crate::state::app::state::AppState;
use anyhow::Result;

pub async fn save_form(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut crate::services::grpc_client::GrpcClient,
) -> Result<()> {
    match logic::handle_save_signal(app_state, path, grpc_client).await? {
        FormOutcome::Saved(result) => {
            let outcome = result.outcome;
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
            app_state.interaction.command_message = match outcome {
                SaveOutcome::NoChange => crate::tr!("status-no-changes"),
                SaveOutcome::UpdatedExisting => crate::tr!("status-entry-updated"),
                SaveOutcome::CreatedNew(_) => crate::tr!("status-entry-created"),
            };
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
        form_state.confirmed_review = None;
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

    let mut saved_values = None;
    if let Some(form_state) = app_state
        .editor_for_instance(&result.editor_instance)
        .map(|editor| editor.data_provider_mut())
    {
        let unchanged_since_save = form_state.edit_version == result.edit_version;
        if matches!(result.outcome, SaveOutcome::CreatedNew(_)) {
            form_state.pending_post_operation = None;
        }

        if unchanged_since_save {
            form_state.version_review_token.clone_from(&result.version_review_token);
            form_state.lookups_suspended = result.lookups_suspended;
            form_state.pending_version = None;
            form_state.journal_id = result.journal_id;
            form_state.id = result.id;
            form_state.record_revision = result.record_revision;
            form_state.total_count = result.total_count;
            form_state.current_position = result.current_position;
            form_state.values = result.values;
            form_state.stored_row_data = result.stored_row_data;
            form_state.hidden_linked_values.clear();
            form_state.hidden_script_values.clear();
            form_state.related_row_cache = result.related_row_cache;
            form_state.invalidate_pending_computed_recompute();
            form_state.value_overrides = result.value_overrides;
            form_state.script_dependency_cache = result.script_dependency_cache;
            form_state.link_display_map.clone_from(&result.link_display_map);
            form_state.resolved_links.clone_from(&result.resolved_links);
            form_state.table_column_types = result.table_column_types;
            form_state.sync_baseline();
            saved_values = Some((
                form_state.id,
                form_state.total_count,
                form_state.current_position,
                form_state.values.clone(),
                form_state.stored_row_data.clone(),
                form_state.related_row_cache.clone(),
                form_state.value_overrides.clone(),
                form_state.script_dependency_cache.clone(),
                form_state.table_column_types.clone(),
            ));
        } else if let SaveOutcome::CreatedNew(id) = result.outcome {
            if form_state.id == 0 {
                form_state.version_review_token.clear();
                form_state.journal_id = result.journal_id;
                form_state.stored_row_data = result.stored_row_data;
                form_state.hidden_linked_values.clear();
                form_state.id = id;
                form_state.record_revision = result.record_revision;
                form_state.total_count = form_state.total_count.max(result.total_count);
                form_state.current_position = result.current_position;
                form_state.update_saved_baseline(result.values, &result.value_overrides);
            }
        } else if matches!(result.outcome, SaveOutcome::UpdatedExisting)
            && form_state.id == result.id
        {
            form_state.version_review_token.clear();
            form_state.journal_id = result.journal_id;
            form_state.record_revision = result.record_revision;
            form_state.stored_row_data = result.stored_row_data;
            form_state.hidden_linked_values.clear();
            form_state.update_saved_baseline(result.values, &result.value_overrides);
        }
    }
    for key in &result.draft_keys {
        app_state.form_drafts.remove(key);
    }
    app_state.clear_form_draft(&result.path, result.current_position, result.id);

    for (instance, editor) in &mut app_state.form_editor {
        if instance == &result.editor_instance || instance.path() != result.path {
            continue;
        }

        let form_state = editor.data_provider_mut();
        if !form_state.has_unsaved_changes && form_state.id == result.id {
            form_state.journal_id = result.journal_id;
        }
    }

    if let Some((
        id,
        total_count,
        current_position,
        values,
        stored_row_data,
        related_row_cache,
        value_overrides,
        script_dependency_cache,
        table_column_types,
    )) = saved_values
    {
        for (instance, editor) in &mut app_state.form_editor {
            if instance == &result.editor_instance || instance.path() != result.path {
                continue;
            }

            let form_state = editor.data_provider_mut();
            if form_state.has_unsaved_changes || form_state.id != id {
                continue;
            }

            form_state.id = id;
            form_state.record_revision = result.record_revision;
            form_state.version_review_token.clone_from(&result.version_review_token);
            form_state.lookups_suspended = result.lookups_suspended;
            form_state.pending_version = None;
            form_state.link_display_map.clone_from(&result.link_display_map);
            form_state.resolved_links.clone_from(&result.resolved_links);
            form_state.journal_id = result.journal_id;
            form_state.total_count = total_count;
            form_state.current_position = current_position;
            form_state.values = values.clone();
            form_state.stored_row_data = stored_row_data.clone();
            form_state.hidden_linked_values.clear();
            form_state.hidden_script_values.clear();
            form_state.related_row_cache = related_row_cache.clone();
            form_state.invalidate_pending_computed_recompute();
            form_state.value_overrides = value_overrides.clone();
            form_state.script_dependency_cache = script_dependency_cache.clone();
            form_state.table_column_types = table_column_types.clone();
            form_state.sync_baseline();
        }
    }

    app_state.interaction.command_message = match result.outcome {
        SaveOutcome::NoChange => crate::tr!("status-no-changes"),
        SaveOutcome::UpdatedExisting => crate::tr!("status-entry-updated"),
        SaveOutcome::CreatedNew(_) => crate::tr!("status-entry-created"),
    };
}
