pub async fn handle_action(
    action: &str,
    form_state: &mut FormState,
    _grpc_client: &mut GrpcClient,
    ideal_cursor_column: &mut usize,
) -> Result<String> {
    if form_state.has_unsaved_changes() {
        return Ok(crate::tr!("status-unsaved-changes"));
    }

    match action {
        "previous_entry" => step_entry(form_state, -1, ideal_cursor_column),
        "next_entry" => step_entry(form_state, 1, ideal_cursor_column),
        _ => return Err(anyhow!("Unknown form action: {}", action)),
    }

    Ok(String::new())
}

pub fn handle_form_action(
    action: &ResolvedAction,
    path: &str,
    state: &AppState,
) -> PageOutcome {
    if state.form_state_for_path_ref(path).is_some_and(|form| form.is_search) {
        if matches!(action, ResolvedAction::Keybind(KeybindAction::ArchiveEntry | KeybindAction::DeleteEntry)) {
            return PageOutcome::none();
        }
        let result = handle_form_action_with_unsaved_state(action, path, false);
        return if result.effects.iter().any(|action| !matches!(action, AppAction::CloseCurrentBuffer | AppAction::Ui(_)))
        {
            PageOutcome::none()
        } else { result };
    }
    if matches!(action, ResolvedAction::Keybind(KeybindAction::ArchiveEntry)) {
        let Some(form) = state.form_state_for_path_ref(path) else {
            return PageOutcome::none();
        };
        if form.id <= 0 {
            return crate::executor::handler::app(AppAction::ShowDialog {
                title: "Archive entry".to_string(),
                message: "Only a saved row can be archived.".to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: crate::ui::handlers::context::DialogPurpose::SaveFormFailed,
            });
        }
        return crate::executor::handler::app(AppAction::ConfirmArchiveFormRow {
            path: path.to_string(),
        });
    }
    if matches!(action, ResolvedAction::Keybind(KeybindAction::DeleteEntry)) {
        let Some(form) = state.form_state_for_path_ref(path) else {
            return PageOutcome::none();
        };
        if form.id <= 0 {
            return crate::executor::handler::app(AppAction::ShowDialog {
                title: "Delete entry".to_string(),
                message: "No saved row is loaded.".to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: crate::ui::handlers::context::DialogPurpose::SaveFormFailed,
            });
        }
        return crate::executor::handler::app(AppAction::ConfirmDeleteFormRow {
            path: path.to_string(),
            record_id: form.id,
        });
    }

    let has_unsaved_changes = state
        .form_state_for_path_ref(path)
        .is_some_and(|form| form.has_unsaved_changes());

    handle_form_action_with_unsaved_state(action, path, has_unsaved_changes)
}

pub fn archive_confirmation_message(form: &FormState) -> String {
    const DISPLAYED_FIELDS: usize = 6;
    const DISPLAYED_VALUE_CHARS: usize = 60;

    let mut saved_fields = form
        .fields
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            !form.is_reference_display(*index)
                && !form.is_child_reference(*index)
                && !form.quantity_ledger_fields.contains(index)
        })
        .map(|(index, field)| {
            let saved_value = form
                .baseline_values
                .get(index)
                .map(String::as_str)
                .unwrap_or_default();
            let display_value = if form.values.get(index).map(String::as_str) == Some(saved_value) {
                form.get_display_value_for_field(index)
            } else {
                saved_value
            };
            let display_value = display_value.replace(['\n', '\r'], " ");
            let mut characters = display_value.chars();
            let shortened = characters
                .by_ref()
                .take(DISPLAYED_VALUE_CHARS)
                .collect::<String>();
            let value = if characters.next().is_some() {
                format!("{shortened}…")
            } else if shortened.is_empty() {
                "(empty)".to_string()
            } else {
                shortened
            };
            format!("{}: {value}", field.original_display_name)
        })
        .collect::<Vec<_>>();

    let hidden_count = saved_fields.len().saturating_sub(DISPLAYED_FIELDS);
    saved_fields.truncate(DISPLAYED_FIELDS);
    if hidden_count > 0 {
        saved_fields.push(format!("… and {hidden_count} more field(s)"));
    }

    let scope = if form.is_global {
        "Global".to_string()
    } else {
        format!("Profile {}", form.profile_name)
    };
    let saved_data = if saved_fields.is_empty() {
        "(no displayable fields)".to_string()
    } else {
        saved_fields.join("\n")
    };
    let unsaved_note = if form.has_unsaved_changes() {
        "\n\nUnsaved edits are not included; the last saved data shown above will be archived."
    } else {
        ""
    };

    format!(
        "Archive the current saved version?\n\nTable: {}\nRow: {}\nScope: {}\n\nSaved data:\n{}{}\n\nExisting references keep this archived version. New references use the next version.",
        form.table_name, form.id, scope, saved_data, unsaved_note
    )
}

pub fn handle_form_action_with_unsaved_state(
    action: &ResolvedAction,
    path: &str,
    has_unsaved_changes: bool,
) -> PageOutcome {
    let app_action = match action {
        ResolvedAction::Keybind(KeybindAction::Save) => Some(AppAction::FormSave {
            path: path.to_string(),
        }),
        ResolvedAction::Keybind(KeybindAction::SaveAndNextEntry) => {
            Some(AppAction::FormSaveAndChangePosition {
                path: path.to_string(),
                delta: 1,
            })
        }
        ResolvedAction::Keybind(KeybindAction::Revert) => Some(AppAction::FormRevert {
            path: path.to_string(),
        }),
        ResolvedAction::Keybind(KeybindAction::RevertAndPreviousEntry) => {
            Some(AppAction::FormRevertAndChangePosition {
                path: path.to_string(),
                delta: -1,
            })
        }
        ResolvedAction::Keybind(KeybindAction::NextEntry) => Some(AppAction::FormChangePosition {
            path: path.to_string(),
            delta: 1,
        }),
        ResolvedAction::Keybind(KeybindAction::PreviousEntry) => {
            Some(AppAction::FormChangePosition {
                path: path.to_string(),
                delta: -1,
            })
        }
        ResolvedAction::Keybind(KeybindAction::GoToDefinition) => {
            Some(AppAction::FormGoToDefinition {
                path: path.to_string(),
            })
        }
        ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)) => Some(
            crate::pages::unsaved_close::close_buffer_or_confirm(has_unsaved_changes),
        ),
        _ => None,
    };

    if let Some(
        AppAction::FormChangePosition { delta, .. }
        | AppAction::FormSaveAndChangePosition { delta, .. }
        | AppAction::FormRevertAndChangePosition { delta, .. },
    ) = &app_action
    {
        tracing::info!(
            target: "form_entry_navigation",
            "form navigation requested: path={} delta={}",
            path,
            delta
        );
    }

    crate::executor::handler::from_action(app_action)
}

fn step_entry(form_state: &mut FormState, delta: i32, ideal_cursor_column: &mut usize) {
    if form_state.active_filter.is_some() && form_state.filter_position.is_none() {
        form_state.current_position = if delta > 0 { 1 } else { form_state.total_count.max(1) };
        form_state.filter_position = Some(form_state.current_position);
        *ideal_cursor_column = 0;
        return;
    }
    if delta > 0 {
        if form_state.current_position <= form_state.total_count {
            form_state.current_position += 1;
            *ideal_cursor_column = 0;
        }
    } else if delta < 0 && form_state.current_position > 1 {
        form_state.current_position -= 1;
        *ideal_cursor_column = 0;
    }
}

fn should_full_refresh_for_canvas_action(
    editor: &tui_pages::canvas::FormEditor<FormState>,
    action: &CanvasAction,
) -> bool {
    let current_field = editor.current_field();
    let current_field_is_link = editor.data_provider().is_link_field(current_field);

    matches!(
        action,
        CanvasAction::Intent(tui_pages::InteractionIntent::Select)
    ) || (current_field_is_link
        && matches!(
            action,
            CanvasAction::NextField
                | CanvasAction::PrevField
                | CanvasAction::MoveUp
                | CanvasAction::MoveDown
                | CanvasAction::MoveFirstLine
                | CanvasAction::MoveLastLine
                | CanvasAction::ExitEditMode
        ))
}

fn should_local_recompute_for_canvas_action(action: &CanvasAction) -> bool {
    action.is_editing_action()
}

fn should_flush_debounced_recompute_for_canvas_action(action: &CanvasAction) -> bool {
    matches!(
        action,
        CanvasAction::NextField
            | CanvasAction::PrevField
            | CanvasAction::MoveUp
            | CanvasAction::MoveDown
            | CanvasAction::MoveLeft
            | CanvasAction::MoveRight
            | CanvasAction::MoveFirstLine
            | CanvasAction::MoveLastLine
            | CanvasAction::ExitEditMode
    )
}

fn should_full_refresh_for_key_event(
    editor: &tui_pages::canvas::FormEditor<FormState>,
    event: &KeyEvent,
) -> bool {
    let current_field = editor.current_field();
    if !editor.data_provider().is_link_field(current_field) {
        return false;
    }

    matches!(
        event.code,
        KeyCode::Tab | KeyCode::BackTab | KeyCode::Esc | KeyCode::Up | KeyCode::Down
    )
}

fn should_local_recompute_for_key_event(event: &KeyEvent) -> bool {
    matches!(event.code, KeyCode::Backspace | KeyCode::Delete)
        || matches!(event.code, KeyCode::Char(_))
            && !event.modifiers.contains(KeyModifiers::CONTROL)
}

fn should_flush_debounced_recompute_for_key_event(event: &KeyEvent) -> bool {
    matches!(
        event.code,
        KeyCode::Tab | KeyCode::BackTab | KeyCode::Esc | KeyCode::Up | KeyCode::Down
    )
}

pub fn handle_canvas_side_effects(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    path: &str,
    action: &CanvasAction,
) {
    if state.form_state_for_path_ref(path).is_some_and(|form| form.is_search) { return; }
    let (should_full_refresh, should_flush_debounce, local_recompute) =
        if let Some(editor) = state.editor_for_path(path) {
            let current_field = editor.current_field();
            let should_full_refresh = should_full_refresh_for_canvas_action(editor, action);
            let should_flush_debounce =
                !should_full_refresh && should_flush_debounced_recompute_for_canvas_action(action);
            let should_local_recompute =
                !should_full_refresh && should_local_recompute_for_canvas_action(action);
            let should_clear_dependents = should_local_recompute
                || matches!(
                    action,
                    CanvasAction::Intent(tui_pages::InteractionIntent::Select)
                );
            if should_clear_dependents {
                let form_state = editor.data_provider_mut();
                scripts::clear_dependent_script_fields(form_state, current_field);
            }
            let local_recompute = if should_local_recompute {
                let form_state = editor.data_provider_mut();
                let version = form_state.next_computed_recompute_version();
                Some((version, form_state.clone()))
            } else {
                None
            };
            (should_full_refresh, should_flush_debounce, local_recompute)
        } else {
            return;
        };

    if matches!(action, CanvasAction::NextField | CanvasAction::PrevField | CanvasAction::MoveUp
        | CanvasAction::MoveDown | CanvasAction::ExitEditMode | CanvasAction::Intent(tui_pages::InteractionIntent::Select))
    {
        if let Some(form) = state.form_state_for_path(path) { form.conversion_preview_pending = true; }
    }
    if should_full_refresh {
        let _ = runtime::schedule_full_computed_refresh(grpc, state, path);
    } else if should_flush_debounce {
        let _ = runtime::flush_debounced_local_recompute(state, grpc, path);
    } else if let Some((version, snapshot)) = local_recompute {
        let editor_instance = state.editor_instance_for_path(path);
        runtime::schedule_debounced_local_recompute(
            state,
            path.to_string(),
            editor_instance,
            snapshot,
            version,
        );
    }
}

pub fn handle_form_content_changed(state: &mut AppState, path: &str, changed_field: usize) {
    let Some((version, snapshot)) = state.editor_for_path(path).map(|editor| {
        let form_state = editor.data_provider_mut();
        scripts::clear_dependent_script_fields(form_state, changed_field);
        let version = form_state.next_computed_recompute_version();
        (version, form_state.clone())
    }) else {
        return;
    };

    let editor_instance = state.editor_instance_for_path(path);
    runtime::schedule_debounced_local_recompute(
        state,
        path.to_string(),
        editor_instance,
        snapshot,
        version,
    );
}

pub fn handle_form_editor_hook_change(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    path: &str,
    changed_field: usize,
    content_changed: bool,
    field_changed: bool,
) {
    if state.form_state_for_path_ref(path).is_some_and(|form| form.is_search) { return; }
    let field_was_link = state
        .editor_for_path_ref(path)
        .is_some_and(|editor| editor.data_provider().is_link_field(changed_field));

    if content_changed {
        handle_form_content_changed(state, path, changed_field);
    }

    if field_changed {
        if let Some(form) = state.form_state_for_path(path) { form.conversion_preview_pending = true; }
        if field_was_link {
            let _ = runtime::schedule_full_computed_refresh(grpc, state, path);
        } else {
            let _ = runtime::flush_debounced_local_recompute(state, grpc, path);
        }
    }
}

pub fn handle_key_side_effects(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    path: &str,
    event: &KeyEvent,
) {
    let (should_full_refresh, should_flush_debounce, local_recompute) =
        if let Some(editor) = state.editor_for_path(path) {
            let current_field = editor.current_field();
            let should_full_refresh = should_full_refresh_for_key_event(editor, event);
            let should_flush_debounce =
                !should_full_refresh && should_flush_debounced_recompute_for_key_event(event);
            let should_local_recompute =
                !should_full_refresh && should_local_recompute_for_key_event(event);
            let local_recompute = if should_local_recompute {
                let form_state = editor.data_provider_mut();
                scripts::clear_dependent_script_fields(form_state, current_field);
                let version = form_state.next_computed_recompute_version();
                Some((version, form_state.clone()))
            } else {
                None
            };
            (should_full_refresh, should_flush_debounce, local_recompute)
        } else {
            return;
        };

    if should_full_refresh || should_flush_debounce {
        if let Some(form) = state.form_state_for_path(path) { form.conversion_preview_pending = true; }
    }
    if should_full_refresh {
        let _ = runtime::schedule_full_computed_refresh(grpc, state, path);
    } else if should_flush_debounce {
        let _ = runtime::flush_debounced_local_recompute(state, grpc, path);
    } else if let Some((version, snapshot)) = local_recompute {
        let editor_instance = state.editor_instance_for_path(path);
        runtime::schedule_debounced_local_recompute(
            state,
            path.to_string(),
            editor_instance,
            snapshot,
            version,
        );
    }
}

/// This is the entry point for side effects.
/// It handles state mutations and async gRPC orchestration.
pub fn handle_side_effect(
    state: &mut crate::state::app::state::AppState,
    grpc: &mut crate::services::grpc_client::GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
    intent: AppAction,
    action_ticket: tui_pages::ActionTicket,
) -> tui_pages::ActionExecution {
    let path = match &intent {
        AppAction::FormSave { path } | AppAction::FormRevert { path }
        | AppAction::FormSaveAndChangePosition { path, .. }
        | AppAction::FormRevertAndChangePosition { path, .. }
        | AppAction::FormChangePosition { path, .. }
        | AppAction::FormFetchData { path, .. }
        | AppAction::TriggerDeleteFormRow { path, .. }
        | AppAction::ArchiveFormRow { path, .. } => Some(path),
        _ => None,
    };
    if path.is_some_and(|path| state.form_state_for_path_ref(path).is_some_and(|form| form.is_search)) {
        state.interaction.command_message = "Filter fields → save applies · Ctrl+g cancels".to_string();
        return tui_pages::ActionExecution::Completed;
    }
    match intent {
        AppAction::FormSave { path } => {
            return crate::pages::forms::event::schedule_save_form(
                state,
                grpc,
                &path,
                action_ticket,
            );
        }
        AppAction::FormSaveAndChangePosition { path, delta } => {
            let saved = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current()
                    .block_on(crate::pages::forms::event::save_form(state, &path, grpc))
            });
            if let Err(error) = saved {
                state.interaction.command_message =
                    crate::tr!("status-save-failed", "error" => error.to_string());
                if is_row_stale(&error) {
                    crate::dialog::functions::show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-row-stale-title"),
                        &format!("{:#}", error),
                        vec![crate::tr!("common-ok")],
                        crate::ui::handlers::context::DialogPurpose::RowStale,
                    );
                }
                return tui_pages::ActionExecution::Failed;
            } else {
                change_position(state, &path, delta);
            }
        }
        AppAction::FormRevert { path } => {
            let reverted = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current()
                    .block_on(crate::pages::forms::event::revert_form(state, &path, grpc))
            });
            if reverted.is_err() {
                return tui_pages::ActionExecution::Failed;
            }
        }
        AppAction::FormRevertAndChangePosition { path, delta } => {
            let reverted = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current()
                    .block_on(crate::pages::forms::event::revert_form(state, &path, grpc))
            });
            if reverted.is_err() {
                return tui_pages::ActionExecution::Failed;
            }
            change_position(state, &path, delta);
        }
        AppAction::FormChangePosition { path, delta } => {
            let will_change_position = state.form_state_for_path_ref(&path).is_some_and(|fs| {
                fs.active_filter.is_some() && fs.filter_position.is_none()
                    || delta > 0 && fs.current_position <= fs.total_count
                    || delta < 0 && fs.current_position > 1
            });
            if will_change_position {
                state.cache_form_draft_for_path(&path);
            }
            change_position(state, &path, delta);
        }
        AppAction::FormFetchData { path } => {
            if state.form_state_for_path_ref(&path).is_some() {
                {
                    let Some(fs) = state.form_state_for_path(&path) else {
                        return tui_pages::ActionExecution::Completed;
                    };
                    let loaded = tokio::task::block_in_place(|| {
                        tokio::runtime::Handle::current().block_on(async {
                            if fs.active_filter.is_some() {
                                crate::services::ui_service::UiService::load_table_data_by_position(
                                    grpc, fs,
                                )
                                .await
                            } else {
                                let delta = if fs.id == 0
                                    || fs.current_position < fs.loaded_position
                                {
                                    -1
                                } else {
                                    1
                                };
                                crate::services::ui_service::UiService::load_adjacent_table_data(
                                    grpc, fs, delta,
                                )
                                .await
                            }
                        })
                    });
                    if loaded.is_err() {
                        return tui_pages::ActionExecution::Failed;
                    }
                }
                state.apply_form_draft_for_current_row(&path);
                crate::pages::forms::cursor::apply_navigation_cursor(state, &path);
            }
        }
        AppAction::ArchiveFormRow { path, save_after } => {
            let Some(form) = state.form_state_for_path_ref(&path).cloned() else {
                return tui_pages::ActionExecution::Failed;
            };
            let result = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(grpc.archive_table_data(
                    common::proto::komp_ac::tables_data::ArchiveTableDataRequest {
                        profile_name: form.profile_name,
                        table_name: form.table_name,
                        id: form.id,
                        expected_revision: form.row_revision,
                    },
                ))
            });
            match result {
                Ok(response) if response.success => {
                    if let Some(form) = state.form_state_for_path(&path) {
                        form.row_revision = response.row_revision;
                    }
                    state.interaction.command_message = format!(
                        "Archived current version for profiles: {}",
                        if response.affected_profiles.is_empty() {
                            "none".to_string()
                        } else {
                            response.affected_profiles.join(", ")
                        }
                    );
                    if save_after {
                        return crate::pages::forms::event::schedule_save_form(
                            state,
                            grpc,
                            &path,
                            action_ticket,
                        );
                    }
                }
                Ok(_) => return tui_pages::ActionExecution::Failed,
                Err(error) => {
                    state.interaction.command_message = format!("Archive failed: {error:#}");
                    return tui_pages::ActionExecution::Failed;
                }
            }
        }
        AppAction::TriggerDeleteFormRow { path, record_id } => {
            if !delete_form_row(state, grpc, orchestrator, &path, record_id) {
                return tui_pages::ActionExecution::Failed;
            }
        }
        _ => {}
    }
    tui_pages::ActionExecution::Completed
}
