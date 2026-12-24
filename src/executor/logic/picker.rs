impl ActionExecutor {
    #[allow(clippy::too_many_arguments)]
    fn route_picker_layer(
        action: &ResolvedAction,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        if !matches!(orchestrator.current_target(), Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))) {
            return RoutingOutcome::continue_routing();
        }

        orchestrator.with_picker(|picker| crate::pages::forms::search::remember_picker(state, picker));

        if orchestrator.with_picker(crate::pages::forms::carry_picker::is_carry).unwrap_or(false) {
            use crate::pages::forms::carry_picker::{self, CarrySide};
            let side = match action {
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Left)) => Some(CarrySide::Source),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Right)) => Some(CarrySide::Target),
                _ => None,
            };
            if let Some(side) = side {
                if carry_picker::route_side(state, orchestrator, side) { return RoutingOutcome::none(); }
            } else if let Some(intent) = Self::interaction_intent_for_action(action) {
                if carry_picker::route_intent(state, orchestrator, intent) { return RoutingOutcome::none(); }
            }
            if let Some(command) = Self::command_for_action(action) {
                if carry_picker::route_command(state, orchestrator, &command) { return RoutingOutcome::none(); }
            }
        }

        match Self::command_for_action(action) {
            Some(KeybindActionCommand::PickerToggle | KeybindActionCommand::PickerToggleCurrent) => {
                return Self::route_page(action.clone(), state, orchestrator, router, grpc,
                    buffer, pane_editors, config, action_ticket);
            }
            Some(KeybindActionCommand::CommandBackspace) => {
                let handled = orchestrator
                    .with_picker_mut(|picker| {
                        let outcome = picker.input_mut().input(KeyEvent {
                            code: KeyCode::Backspace,
                            modifiers: crossterm::event::KeyModifiers::empty(),
                            kind: KeyEventKind::Press,
                            state: crossterm::event::KeyEventState::empty(),
                        });
                        if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Ignored) {
                            return false;
                        }
                        picker.refresh_filter();
                        overlay_input::refresh_picker_after_query_change(
                            state, grpc, router, picker,
                        );
                        true
                    })
                    .unwrap_or(false);
                return if handled {
                    RoutingOutcome::none()
                } else {
                    RoutingOutcome::continue_routing()
                };
            }
            Some(KeybindActionCommand::CommandAutocomplete) => {
                let handled = orchestrator
                    .with_picker_mut(|picker| {
                        let outcome = picker.autocomplete_selected();
                        if matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled) {
                            overlay_input::refresh_picker_after_query_change(
                                state, grpc, router, picker,
                            );
                        }
                        matches!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled)
                    })
                    .unwrap_or(false);
                return if handled {
                    RoutingOutcome::none()
                } else {
                    RoutingOutcome::continue_routing()
                };
            }
            Some(_) => return RoutingOutcome::continue_routing(),
            None => {}
        }

        let intent = match action {
            ResolvedAction::Intent(intent) => *intent,
            _ => {
                let Some(nav) = Self::navigation_for_action(action) else {
                    return RoutingOutcome::continue_routing();
                };
                match nav {
                    KeybindDefaults::Up | KeybindDefaults::Left | KeybindDefaults::Prev => {
                        tui_pages::InteractionIntent::Move(tui_pages::InteractionMovement::Previous)
                    }
                    KeybindDefaults::Down | KeybindDefaults::Right | KeybindDefaults::Next => {
                        tui_pages::InteractionIntent::Move(tui_pages::InteractionMovement::Next)
                    }
                    KeybindDefaults::Select => tui_pages::InteractionIntent::Select,
                    KeybindDefaults::Escape => tui_pages::InteractionIntent::Exit,
                }
            }
        };
        let response = orchestrator
            .with_picker_mut(|picker| {
                let response = picker.handle_interaction_intent(intent);
                if matches!(
                    intent,
                    tui_pages::InteractionIntent::Move(
                        tui_pages::InteractionMovement::Next
                        | tui_pages::InteractionMovement::PageNext(_)
                        | tui_pages::InteractionMovement::Last
                    )
                ) && response
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, tui_pages::PickerEffect::SelectionChanged))
                {
                    crate::pages::forms::picker::schedule_form_picker_fetch_more_if_needed(
                        state, grpc, picker,
                    );
                }
                if response
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, tui_pages::PickerEffect::QueryChanged))
                {
                    overlay_input::refresh_picker_after_query_change(state, grpc, router, picker);
                }
                response
            })
            .unwrap_or_else(RoutingOutcome::continue_routing);

        if response
            .effects
            .iter()
            .any(|effect| matches!(effect, tui_pages::PickerEffect::Activate(_)))
        {
            return Self::activate_picker_selection(
                state,
                orchestrator,
                router,
                terminal,
                grpc,
                command_resolver,
                navigation_state,
                config,
                buffer,
                pane_editors,
                action_ticket,
            );
        }

        RoutingOutcome {
            routing: response.routing,
            effects: Vec::new(),
            execution: tui_pages::ActionExecution::Completed,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn activate_picker_selection(
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        if orchestrator.with_picker(crate::pages::healthcheck::is_healthcheck).unwrap_or(false) {
            return crate::pages::healthcheck::activate(state, orchestrator)
                .map(RoutingOutcome::effect).unwrap_or_else(RoutingOutcome::none);
        }
        if orchestrator.with_picker(crate::pages::posting_templates::picker::is_posting_templates).unwrap_or(false) {
            crate::pages::posting_templates::picker::activate(state, orchestrator, router);
            return RoutingOutcome::none();
        }
        if orchestrator.with_picker(crate::pages::accounting::picker::is_accounting).unwrap_or(false) {
            return crate::pages::accounting::picker::activate(state, grpc, orchestrator, router)
                .map(RoutingOutcome::effect).unwrap_or_else(RoutingOutcome::none);
        }

        if orchestrator.with_picker(crate::pages::forms::carry_picker::is_carry).unwrap_or(false) {
            crate::pages::forms::carry_picker::activate(state, orchestrator);
            return RoutingOutcome::none();
        }

        // The keybinding reference answers for its own rows. A reference-only
        // row documents a verb the keymap cannot dispatch: it leaves the
        // overlay open so browsing continues, rather than falling through to
        // the page handling below, which is about entirely different pickers.
        if orchestrator
            .with_picker(crate::picker::ClientPickerExt::is_keybindings_mode)
            .unwrap_or(false)
        {
            let selected = orchestrator
                .with_picker(crate::command_palette::keybindings::selected_action)
                .flatten();
            let Some(selected_action) = selected else {
                return RoutingOutcome::none();
            };
            orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
            let outcome = Self::route_global(
                selected_action,
                state,
                orchestrator,
                router,
                buffer,
                pane_editors,
                terminal,
                grpc,
                command_resolver,
                navigation_state,
                config,
                action_ticket,
            );
            return if outcome.routing == ActionRouting::Continue {
                RoutingOutcome::none()
            } else {
                outcome
            };
        }

        if matches!(router.current, Page::AddValidation(_)) {
            return Self::handle_app_action(
                AppAction::SelectAddValidationLibrarySearchResult,
                state,
                orchestrator,
                grpc,
                router,
                config,
                buffer,
                pane_editors,
            )
            .map(RoutingOutcome::effect)
            .unwrap_or_else(RoutingOutcome::none);
        }
        if matches!(router.current, Page::AddValidationSet(_)) {
            return Self::handle_app_action(
                AppAction::SelectAddValidationSetLibrarySearchResult,
                state,
                orchestrator,
                grpc,
                router,
                config,
                buffer,
                pane_editors,
            )
            .map(RoutingOutcome::effect)
            .unwrap_or_else(RoutingOutcome::none);
        }
        if crate::pages::forms::search::active(state) {
            let target = orchestrator.with_picker(|picker| {
                if crate::pages::forms::picker::selected_target_row(picker).is_some() { return None; }
                crate::pages::forms::picker::selected_hit_target(picker)
            }).flatten();
            if let Some((table, id)) = target {
                let profile = state.form_search.as_ref().and_then(|session| state.form_editor.get(&session.editor))
                    .map(|editor| editor.data_provider().profile_name.clone()).unwrap_or_default();
                crate::pages::forms::search::finish(state, buffer, pane_editors, router, orchestrator);
                let path = format!("{profile}/{table}");
                if let Some(form) = state.form_state_for_path(&path) { form.active_filter = None; }
                crate::pages::forms::picker::set_pending_selection(state, path.clone(), id);
                return if matches!(&router.current, Page::Form(current) if current == &path) {
                    RoutingOutcome::none()
                } else { RoutingOutcome::effect(AppAction::Navigate(AppView::Form(path))) };
            }
        }
        crate::picker::logic::select_picker_entry(state, orchestrator, grpc, router)
            .map(RoutingOutcome::effect)
            .unwrap_or_else(RoutingOutcome::none)
    }

    #[allow(clippy::too_many_arguments)]
    fn route_focus_navigation(
        nav: &KeybindDefaults,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        grpc: &mut GrpcClient,
        config: &Config,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        if matches!(nav, KeybindDefaults::Up | KeybindDefaults::Down)
            && crate::dialog::ui::scroll_review(orchestrator, matches!(nav, KeybindDefaults::Down))
        {
            return RoutingOutcome::none();
        }
        match nav {
            KeybindDefaults::Up | KeybindDefaults::Left | KeybindDefaults::Prev => {
                orchestrator.apply_client_focus_intent(FocusIntent::Prev);
                RoutingOutcome::none()
            }
            KeybindDefaults::Down | KeybindDefaults::Right | KeybindDefaults::Next => {
                orchestrator.apply_client_focus_intent(FocusIntent::Next);
                RoutingOutcome::none()
            }
            KeybindDefaults::Select => {
                let current_focus = orchestrator.current_target();

                if let Some(FocusTarget::ModalItem(index)) = current_focus {
                    if let Some(dialog_data) = orchestrator.get_dialog_data() {
                        if !dialog_data.buttons.is_empty() {
                            let purpose = orchestrator.get_dialog_purpose();
                            orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
                            return Self::handle_dialog_result(
                                DialogResult::Selected { purpose, index },
                                state,
                                buffer,
                                pane_editors,
                                router,
                                Some(orchestrator),
                            )
                            .map(|app_action| {
                                Self::dispatch_app_action(
                                    app_action,
                                    state,
                                    orchestrator,
                                    grpc,
                                    router,
                                    config,
                                    buffer,
                                    pane_editors,
                                    action_ticket,
                                )
                            })
                            .unwrap_or_else(RoutingOutcome::none);
                        }
                    }
                }

                crate::executor::handler::focus(FocusIntent::Activate)
            }
            KeybindDefaults::Escape => {
                if orchestrator.is_dialog_visible() {
                    orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
                    return Self::handle_dialog_result(
                        DialogResult::Dismissed,
                        state,
                        buffer,
                        pane_editors,
                        router,
                        Some(orchestrator),
                    )
                    .map(|app_action| {
                        Self::dispatch_app_action(
                            app_action,
                            state,
                            orchestrator,
                            grpc,
                            router,
                            config,
                            buffer,
                            pane_editors,
                            action_ticket,
                        )
                    })
                    .unwrap_or_else(RoutingOutcome::none);
                }
                if orchestrator.is_inside_section() {
                    orchestrator.apply_client_focus_intent(FocusIntent::LeaveSection);
                }
                orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
                RoutingOutcome::none()
            }
        }
    }

}
