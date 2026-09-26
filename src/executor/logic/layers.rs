impl ActionExecutor {
    async fn validate_import_targets_empty(
        state: &mut AppState,
        grpc: &mut GrpcClient,
        profile_name: &str,
        table_name: &str,
    ) -> Result<()> {
        if profile_name.trim().is_empty() {
            return Ok(());
        }

        if state.profile_tree.profiles.is_empty() {
            state.profile_tree = crate::table_scope::load_profile_tree(grpc).await?;
        }

        let tables = Self::import_target_tables(state, profile_name, table_name)?;
        let mut non_empty = Vec::new();
        for table in &tables {
            let count = grpc
                .get_table_data_count(profile_name.to_string(), table.clone())
                .await
                .with_context(|| format!("Failed to count rows in table '{}'", table))?;
            if count > 0 {
                non_empty.push(format!("{} ({})", table, count));
            }
        }

        if !non_empty.is_empty() {
            bail!(
                "Only empty tables can import data. These table(s) already contain data: {}",
                non_empty.join(", ")
            );
        }

        Ok(())
    }

    fn import_target_tables(
        state: &AppState,
        profile_name: &str,
        table_name: &str,
    ) -> Result<Vec<String>> {
        let selected_tables =
            crate::pages::import_export::export::data::parse_target_tables(table_name);
        if !selected_tables.is_empty() {
            return Ok(selected_tables);
        }

        let profile = state
            .profile_tree
            .profiles
            .iter()
            .find(|profile| profile.name == profile_name)
            .with_context(|| format!("Selected profile '{}' is not available", profile_name))?;
        Ok(profile
            .tables
            .iter()
            .map(|table| table.name.clone())
            .collect())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn execute_layer(
        layer: ClientActionLayer,
        resolution: &ActionResolution,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        grpc: &mut GrpcClient,
        router: &mut Router,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        terminal: &mut TerminalCore,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        config: &Config,
        action_ticket: tui_pages::ActionTicket,
    ) -> (ActionRouting, tui_pages::ActionExecution) {
        let outcome = match layer {
            ClientActionLayer::Canvas => Self::route_canvas_layer(
                resolution,
                state,
                orchestrator,
                router,
                grpc,
                command_resolver,
                navigation_state,
            ),
            ClientActionLayer::CommandBar => Self::route_command_bar_layer(
                resolution,
                state,
                orchestrator,
                command_resolver,
                navigation_state,
            ),
            ClientActionLayer::FindFile => Self::route_find_file_layer(
                resolution,
                state,
                orchestrator,
                command_resolver,
                navigation_state,
                grpc,
                config,
            ),
            ClientActionLayer::Intro => match resolution {
                ActionResolution::GlobalLogic(
                    action @ ResolvedAction::Keybind(
                        KeybindAction::IntroTableDigit(_) | KeybindAction::IntroTableBackspace,
                    ),
                ) if matches!(
                    orchestrator.current_target(),
                    Some(FocusTarget::Button(crate::focus_manager::Control::Button(index)))
                        if index == crate::pages::intro::IntroButton::Continue
                ) =>
                {
                    let ResolvedAction::Keybind(action) = action else {
                        unreachable!();
                    };
                    crate::pages::intro::handle_intro_table_input(action, router)
                }
                _ => match Self::navigation_for_resolution(resolution) {
                    Some(nav) => {
                        crate::pages::intro::handle_intro_nav(&nav, orchestrator, router, state)
                    }
                    None => RoutingOutcome::continue_routing(),
                },
            },
            ClientActionLayer::Picker => Self::route_picker_layer(
                resolution,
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
            ),
            ClientActionLayer::Page => match resolution {
                ActionResolution::PageLogic { action, .. } => Self::route_page(
                    action.clone(),
                    state,
                    orchestrator,
                    router,
                    grpc,
                    buffer,
                    pane_editors,
                    config,
                    action_ticket,
                ),
                _ => RoutingOutcome::continue_routing(),
            },
            ClientActionLayer::Focus => match Self::navigation_for_resolution(resolution) {
                Some(nav) => Self::route_focus_navigation(
                    &nav,
                    state,
                    orchestrator,
                    router,
                    grpc,
                    config,
                    buffer,
                    pane_editors,
                    action_ticket,
                ),
                None => RoutingOutcome::continue_routing(),
            },
            ClientActionLayer::Application => {
                let action = match resolution {
                    ActionResolution::PageLogic { action, .. }
                    | ActionResolution::GlobalLogic(action) => Some(action.clone()),
                    _ => None,
                };
                match action {
                    Some(action) => Self::route_global(
                        action,
                        state,
                        orchestrator,
                        router,
                        terminal,
                        grpc,
                        command_resolver,
                        navigation_state,
                        config,
                        action_ticket,
                    ),
                    // CanvasLogic / Type / Wait / Unresolved resolutions are
                    // owned by earlier layers; if one reaches the final layer
                    // the application has nothing to do with it, so the action
                    // stays unresolved and the runtime fallback may claim it.
                    None => RoutingOutcome::continue_routing(),
                }
            }
        };

        let execution = outcome.execution;
        for event in outcome.effects {
            let event = if matches!(&event, AppAction::Accounting(_) | AppAction::AccountingMutation(_)) {
                Self::handle_app_action(event, state, orchestrator, grpc, router, config, buffer, pane_editors)
            } else { Some(event) };
            if let Some(event) = event {
                if matches!(&event, AppAction::ForceQuit) { global_handlers::force_quit(state, terminal); }
                else { Self::apply_action(event, state, buffer, pane_editors, router, orchestrator); }
            }
        }
        (outcome.routing, execution)
    }

    fn navigation_for_resolution(resolution: &ActionResolution) -> Option<KeybindDefaults> {
        let action = Self::action_for_resolution(resolution)?;
        match action {
            ResolvedAction::Intent(intent) => Some(match intent {
                tui_pages::InteractionIntent::Move(
                    tui_pages::InteractionMovement::Previous
                    | tui_pages::InteractionMovement::PagePrevious(_)
                    | tui_pages::InteractionMovement::First,
                ) => KeybindDefaults::Prev,
                tui_pages::InteractionIntent::Move(
                    tui_pages::InteractionMovement::Next
                    | tui_pages::InteractionMovement::PageNext(_)
                    | tui_pages::InteractionMovement::Last,
                ) => KeybindDefaults::Next,
                tui_pages::InteractionIntent::Select => KeybindDefaults::Select,
                tui_pages::InteractionIntent::Exit => KeybindDefaults::Escape,
            }),
            ResolvedAction::Keybind(KeybindAction::Navigation(nav)) => Some(nav.clone()),
            _ => None,
        }
    }

    fn action_for_resolution(resolution: &ActionResolution) -> Option<&ResolvedAction> {
        match resolution {
            ActionResolution::PageLogic { action, .. }
            | ActionResolution::GlobalLogic(action)
            | ActionResolution::CanvasLogic { action } => Some(action),
            _ => None,
        }
    }

    fn command_for_resolution(resolution: &ActionResolution) -> Option<&KeybindActionCommand> {
        match Self::action_for_resolution(resolution)? {
            ResolvedAction::Keybind(KeybindAction::CommandLine(command)) => Some(command),
            _ => None,
        }
    }

    fn route_command_bar_layer(
        resolution: &ActionResolution,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
    ) -> RoutingOutcome<AppAction> {
        if !matches!(orchestrator.current_target(), Some(FocusTarget::Overlay(crate::focus_manager::Control::CommandBar))) {
            return RoutingOutcome::continue_routing();
        }

        if let Some(nav) = Self::navigation_for_resolution(resolution) {
            return handler::handle_command_bar_nav(
                &nav,
                state,
                orchestrator,
                command_resolver,
                navigation_state,
            );
        }

        match Self::command_for_resolution(resolution) {
            Some(KeybindActionCommand::CommandBackspace) => {
                let target = orchestrator.current_target();
                CommandHandler::backspace(
                    target.as_ref(),
                    state,
                    command_resolver,
                    navigation_state,
                );
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandAutocomplete) => {
                CommandHandler::cycle_completions(state, command_resolver, true);
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandAutocompletePrevious) => {
                CommandHandler::cycle_completions(state, command_resolver, false);
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandIncomplete) => {
                CommandHandler::show_incomplete(state);
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandUnknown) => {
                CommandHandler::show_unknown(state);
                let target = orchestrator.current_target();
                CommandHandler::close(
                    target.as_ref(),
                    state,
                    orchestrator,
                    command_resolver,
                    navigation_state,
                );
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::EnterCommandMode) => RoutingOutcome::none(),
            _ => RoutingOutcome::continue_routing(),
        }
    }

    fn route_find_file_layer(
        resolution: &ActionResolution,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
        grpc: &mut GrpcClient,
        config: &Config,
    ) -> RoutingOutcome<AppAction> {
        if !matches!(
            orchestrator.current_target(),
            Some(FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette))
        ) {
            return RoutingOutcome::continue_routing();
        }

        if let Some(nav) = Self::navigation_for_resolution(resolution) {
            return handler::handle_find_file_nav(
                &nav,
                state,
                orchestrator,
                command_resolver,
                navigation_state,
                grpc,
                config,
            );
        }

        match Self::command_for_resolution(resolution) {
            Some(KeybindActionCommand::CommandBackspace) => {
                let target = orchestrator.current_target();
                CommandHandler::backspace(
                    target.as_ref(),
                    state,
                    command_resolver,
                    navigation_state,
                );
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::CommandAutocomplete) => {
                navigation_state.autocomplete_selected();
                state.interaction.command_message.clear();
                RoutingOutcome::none()
            }
            Some(KeybindActionCommand::FindFilePaletteToggle) => {
                let target = orchestrator.current_target();
                CommandHandler::close(
                    target.as_ref(),
                    state,
                    orchestrator,
                    command_resolver,
                    navigation_state,
                );
                CommandHandler::open_find_file(state, orchestrator, navigation_state);
                RoutingOutcome::none()
            }
            _ => match Self::action_for_resolution(resolution) {
                Some(ResolvedAction::Canvas(CanvasAction::MoveDown | CanvasAction::NextField)) => {
                    navigation_state.select_next();
                    state.interaction.command_message.clear();
                    RoutingOutcome::none()
                }
                Some(ResolvedAction::Canvas(CanvasAction::MoveUp | CanvasAction::PrevField)) => {
                    navigation_state.select_previous();
                    state.interaction.command_message.clear();
                    RoutingOutcome::none()
                }
                _ => RoutingOutcome::continue_routing(),
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn route_canvas_layer(
        resolution: &ActionResolution,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        grpc: &mut GrpcClient,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
    ) -> RoutingOutcome<AppAction> {
        match resolution {
            ActionResolution::CanvasLogic { action } => {
                let current_focus = orchestrator.current_target();
                let ResolvedAction::Canvas(canvas_action) = action else {
                    return RoutingOutcome::continue_routing();
                };
                match router.current.handle_canvas_action(
                    state,
                    grpc,
                    current_focus.as_ref(),
                    canvas_action,
                ) {
                    PageCanvasOutcome::Handled(intent) => {
                        if let Some(intent) = intent {
                            tracing::info!("Applying focus intent from canvas: {:?}", intent);
                            orchestrator.apply_client_focus_intent(intent);
                        }
                        RoutingOutcome::none()
                    }
                    PageCanvasOutcome::Unhandled => RoutingOutcome::continue_routing(),
                }
            }
            ActionResolution::Type(chord) => {
                let intent = Self::route_type(
                    *chord,
                    state,
                    orchestrator,
                    router,
                    grpc,
                    command_resolver,
                    navigation_state,
                );
                if let Some(intent) = intent {
                    orchestrator.apply_client_focus_intent(intent);
                }
                RoutingOutcome::none()
            }
            _ => RoutingOutcome::continue_routing(),
        }
    }

}
