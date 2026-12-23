impl ActionExecutor {
    fn show_keybindings_picker(
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        config: &Config,
    ) {
        match crate::command_palette::keybindings::build_picker(config) {
            Ok(picker) => {
                orchestrator.apply_client_focus_intent(crate::focus_manager::show_picker(picker))
            }
            Err(error) => {
                state.interaction.command_message =
                    format!("Failed to open keybindings picker: {}", error);
            }
        }
    }

    pub(crate) fn route_type(
        chord: KeyChord,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
    ) -> Option<FocusIntent> {
        let current_focus = orchestrator.current_target();
        let ev = KeyEvent {
            code: chord.code,
            modifiers: chord.modifiers,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::empty(),
        };

        if matches!(current_focus, Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))) {
            if state.carry_picker.as_ref().is_some_and(|carry| !carry.accepts_query()) { return None; }
            orchestrator.with_picker_mut(|picker| {
                let outcome = input_picker_query(picker, ev);
                if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled) {
                    overlay_input::refresh_picker_after_query_change(state, grpc, router, picker);
                }
            });
            return None;
        }

        if matches!(current_focus, Some(FocusTarget::Overlay(crate::focus_manager::Control::CommandBar))) {
            let before = state.interaction.command_input.text().to_string();
            let _ = state.interaction.command_input.input_mut().input(ev);
            if before != state.interaction.command_input.text() {
                state.interaction.command_input.input_changed();
                CommandHandler::refresh_completions(state, command_resolver);
            }
            return None;
        }

        if matches!(current_focus, Some(FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette))) {
            let outcome = navigation_state.handle_input_key(ev);
            if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled) {
                state.interaction.command_message.clear();
            }
            return None;
        }

        // Check if overlay input should handle the character
        if let Some(ref target) = current_focus {
            if overlay_input::is_input_overlay(target) {
                if let KeyCode::Char(c) = chord.code {
                    let result = overlay_input::route_char(
                        target,
                        c,
                        state,
                        command_resolver,
                        navigation_state,
                    );
                    if matches!(result, overlay_input::OverlayInputResult::Consumed) {
                        return None;
                    }
                }
            }
        }

        if matches!(
            current_focus,
            Some(FocusTarget::Component(_) | FocusTarget::InternalComponent(_))
        ) {
            return None;
        }

        None
    }

    #[allow(clippy::too_many_arguments)]
    fn route_global(
        action: ResolvedAction,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        match action {
            ResolvedAction::Activate(_) | ResolvedAction::Intent(_) => RoutingOutcome::continue_routing(),
            ResolvedAction::Keybind(kb) => match kb {
                // App-level
                KeybindAction::ForceQuit => {
                    global_handlers::force_quit(state, terminal);
                    RoutingOutcome::none()
                }
                KeybindAction::ToggleSidebar => {
                    global_handlers::toggle_sidebar(state);
                    RoutingOutcome::none()
                }

                // Form-level
                KeybindAction::Save => {
                    let execution = global_handlers::save_form(
                        state,
                        grpc,
                        orchestrator,
                        router,
                        action_ticket,
                    );
                    RoutingOutcome::none().with_execution(execution)
                }
                KeybindAction::Revert => {
                    let execution = global_handlers::revert_form(
                        state,
                        grpc,
                        orchestrator,
                        router,
                        action_ticket,
                    );
                    RoutingOutcome::none().with_execution(execution)
                }
                KeybindAction::SaveAndQuit => {
                    if let Page::Form(path) = &router.current {
                        let saved = tokio::task::block_in_place(|| {
                            tokio::runtime::Handle::current()
                                .block_on(crate::pages::forms::event::save_form(state, path, grpc))
                        });
                        if let Err(error) = saved {
                            let editor = state.editor_instance_for_path(path);
                            if crate::ui::handlers::async_results::show_save_confirmation(state, orchestrator, &editor, &error) {
                                return RoutingOutcome::none();
                            }
                            crate::dialog::functions::show_dialog(
                                orchestrator,
                                &crate::tr!("dialog-save-failed-title"),
                                &format!("{error:#}"),
                                vec![crate::tr!("common-ok")],
                                crate::ui::handlers::context::DialogPurpose::SaveFormFailed,
                            );
                            return RoutingOutcome::none();
                        }
                    }
                    global_handlers::force_quit(state, terminal);
                    RoutingOutcome::none()
                }

                // Command line actions that may produce events
                KeybindAction::CommandLine(cmd) => {
                    let current = orchestrator.current_target();
                    let target = current.as_ref();

                    match cmd {
                        KeybindActionCommand::CancelFormSearch => {
                            crate::pages::forms::search::finish(state, buffer, pane_editors, router, orchestrator);
                            state.interaction.keybinding_menu = None;
                            RoutingOutcome::none()
                        }
                        KeybindActionCommand::EnterCommandMode => {
                            if matches!(target, Some(FocusTarget::Overlay(
                                crate::focus_manager::Control::Picker | crate::focus_manager::Control::FindFilePalette
                                | crate::focus_manager::Control::SearchPalette))) {
                                return RoutingOutcome::none();
                            }
                            crate::bottom_panel::handler::CommandHandler::open(
                                state,
                                orchestrator,
                                command_resolver,
                            );
                            RoutingOutcome::none()
                        }
                        KeybindActionCommand::CommandBackspace
                        | KeybindActionCommand::CommandAutocomplete
                        | KeybindActionCommand::CommandAutocompletePrevious => {
                            RoutingOutcome::continue_routing()
                        }
                        KeybindActionCommand::FindFilePaletteToggle => {
                            CommandHandler::close(
                                target,
                                state,
                                orchestrator,
                                navigation_state,
                            );
                            CommandHandler::open_find_file(state, orchestrator, navigation_state);
                            RoutingOutcome::none()
                        }
                        KeybindActionCommand::Keybindings => {
                            CommandHandler::close(target, state, orchestrator, navigation_state);
                            RoutingOutcome::effect(AppAction::Navigate(AppView::Keybindings))
                        }
                        KeybindActionCommand::Print => {
                            let mut context = if let Page::Form(path) = &router.current {
                                state
                                    .form_state_for_path_ref(path)
                                    .map(|form_state| PrintContext {
                                        path: path.clone(),
                                        profile_name: form_state.profile_name.clone(),
                                        table_name: form_state.table_name.clone(),
                                        row_id: form_state.id,
                                        position: form_state.current_position,
                                        enabled_document_templates: Vec::new(),
                                    })
                            } else {
                                None
                            };
                            if let Some(context) = context.as_mut() {
                                context.enabled_document_templates =
                                    match crate::pages::print::logic::list_enabled_document_templates(
                                        grpc,
                                        &context.profile_name,
                                    ) {
                                        Ok(templates) => templates,
                                        Err(message) => {
                                            state.interaction.command_message = message.clone();
                                            CommandHandler::close(
                                                target,
                                                state,
                                                orchestrator,
                                                navigation_state,
                                            );
                                            orchestrator.apply_client_focus_intent(
                                                crate::focus_manager::show_dialog(DialogData::new(
                                                    "Print templates",
                                                    &message,
                                                    vec![crate::tr!("common-ok")],
                                                    crate::ui::handlers::context::DialogPurpose::
                                                        ServerRequestFailed,
                                                )),
                                            );
                                            return RoutingOutcome::none();
                                        }
                                    };
                                if let Err(message) =
                                    crate::pages::print::logic::hydrate_automatic_parent_sources(
                                        state, grpc, context,
                                    )
                                {
                                    state.interaction.command_message = message;
                                }
                            }
                            CommandHandler::close(
                                target,
                                state,
                                orchestrator,
                                navigation_state,
                            );
                            RoutingOutcome::effect(AppAction::Navigate(AppView::Print { context }))
                        }
                        KeybindActionCommand::Accounting(action) => {
                            CommandHandler::close(target, state, orchestrator, navigation_state);
                            RoutingOutcome::effect(AppAction::Accounting(action))
                        }
                        KeybindActionCommand::OpenPreview(kind) => {
                            CommandHandler::close(
                                target,
                                state,
                                orchestrator,
                                navigation_state,
                            );
                            RoutingOutcome::effect(AppAction::OpenPreview { kind })
                        }
                        KeybindActionCommand::PickerToggle
                        | KeybindActionCommand::PickerToggleCurrent
                        | KeybindActionCommand::ToggleFilter => {
                            // No page owns a picker to toggle; the command is
                            // recognized and consumed without an effect.
                            RoutingOutcome::none()
                        }
                        KeybindActionCommand::ToggleGridView | KeybindActionCommand::FormFilter => RoutingOutcome::none(),
                        KeybindActionCommand::KeybindingsPicker => {
                            Self::show_keybindings_picker(state, orchestrator, config);
                            RoutingOutcome::none()
                        }
                        KeybindActionCommand::Keys(_) => RoutingOutcome::none(),
                        KeybindActionCommand::ToggleBufferList
                        | KeybindActionCommand::CarryNextAction | KeybindActionCommand::CarryPreviousAction
                        | KeybindActionCommand::CarryRule | KeybindActionCommand::CarryDeleteRule
                        | KeybindActionCommand::CarrySearch | KeybindActionCommand::CarrySwitchScope => RoutingOutcome::none(),
                    }
                }

                // Buffer actions
                KeybindAction::Buffer(buf) => match buf {
                    KeybindActionBuffer::NextBuffer => {
                        debug!("Buffer: next");
                        RoutingOutcome::effect(AppAction::NextBuffer)
                    }
                    KeybindActionBuffer::PreviousBuffer => {
                        debug!("Buffer: previous");
                        RoutingOutcome::effect(AppAction::PreviousBuffer)
                    }
                    KeybindActionBuffer::CloseBuffer => {
                        debug!("Buffer: close");
                        RoutingOutcome::effect(AppAction::CloseCurrentBuffer)
                    }
                },

                KeybindAction::Pane(pane) => match pane {
                    KeybindActionPane::SplitVertical => {
                        RoutingOutcome::effect(AppAction::SplitVertical)
                    }
                    KeybindActionPane::SplitHorizontal => {
                        RoutingOutcome::effect(AppAction::SplitHorizontal)
                    }
                    KeybindActionPane::ClosePane => RoutingOutcome::effect(AppAction::ClosePane),
                    KeybindActionPane::FocusNextPane => {
                        RoutingOutcome::effect(AppAction::FocusNextPane)
                    }
                    KeybindActionPane::FocusPrevPane => {
                        RoutingOutcome::effect(AppAction::FocusPrevPane)
                    }
                },

                // Navigation in general mode
                KeybindAction::Navigation(_) => RoutingOutcome::continue_routing(),
                _ => {
                    debug!("Unhandled keybind: {:?}", kb);
                    // The application layer has no meaning for this action;
                    // decline so the runtime fallback may claim the key.
                    RoutingOutcome::continue_routing()
                }
            },

            ResolvedAction::Focus(intent) => {
                orchestrator.apply_client_focus_intent(intent);
                RoutingOutcome::none()
            }

            ResolvedAction::Canvas(_) => RoutingOutcome::continue_routing(),
        }
    }

}

fn input_picker_query(
    picker: &mut crate::picker::PickerData,
    event: KeyEvent,
) -> tui_pages::canvas::TextInputEventOutcome {
    let before = picker.input_ref().text();
    let outcome = picker.input_mut().input(event);
    if before != picker.input_ref().text() {
        picker.refresh_filter();
        picker.set_selected_filtered_index(Some(0));
    }
    outcome
}

#[cfg(test)]
mod picker_query_tests {
    use super::*;
    use crate::picker::{PickerData, PickerEntry};

    #[test]
    fn picker_query_changes_select_first_match_but_cursor_moves_keep_selection() {
        let mut picker = PickerData::with_entries(vec![
            PickerEntry::new("tuitest_quotes", vec![]),
            PickerEntry::new("stock_results", vec![]),
        ]);
        picker.set_selected_filtered_index(Some(1));
        input_picker_query(&mut picker, KeyEvent::new(KeyCode::Left, crossterm::event::KeyModifiers::NONE));
        assert_eq!(picker.selected_entry().unwrap().label, "stock_results");
        input_picker_query(&mut picker, KeyEvent::new(KeyCode::Char('t'), crossterm::event::KeyModifiers::NONE));
        assert_eq!(picker.selected_entry().unwrap().label, "tuitest_quotes");
        picker.set_selected_filtered_index(Some(1));
        input_picker_query(&mut picker, KeyEvent::new(KeyCode::Backspace, crossterm::event::KeyModifiers::NONE));
        assert_eq!(picker.selected_entry().unwrap().label, "tuitest_quotes");
        picker.input_mut().set_text("no_such_table");
        picker.refresh_filter();
        input_picker_query(&mut picker, KeyEvent::new(KeyCode::Char('z'), crossterm::event::KeyModifiers::NONE));
        assert!(picker.selected_entry().is_none());
    }
}
