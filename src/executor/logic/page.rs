impl ActionExecutor {
    fn route_page(
        action: ResolvedAction,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        router: &mut Router,
        grpc: &mut GrpcClient,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        config: &Config,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        let focus = orchestrator.current_target();
        if let Page::PostingTemplates(profile) = &router.current {
            if matches!(action, ResolvedAction::Intent(tui_pages::InteractionIntent::Select)) {
                if let Some(FocusTarget::SectionItem { section, item }) = focus.as_ref()
                    && *section == crate::pages::posting_templates::state::LIST_SECTION
                    && let Some(id) = state.posting_templates.lists.get(profile).and_then(|list| list.template_id(*item))
                {
                    let profile = profile.clone();
                    let result = tokio::task::block_in_place(|| {
                        tokio::runtime::Handle::current().block_on(crate::pages::posting_templates::logic::open_template(state, grpc, profile, id))
                    });
                    return match result {
                        Ok(action) => RoutingOutcome::effect(action),
                        Err(error) => {
                            state.interaction.command_message = format!("{error:#}");
                            RoutingOutcome::none()
                        }
                    };
                }
            }
            if matches!(action, ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)) {
                return RoutingOutcome::effect(AppAction::CloseCurrentBuffer);
            }
        }
        if let Page::PostingTemplate(key) = &router.current {
            if let Some(action) = crate::pages::posting_templates::widgets::page_action(&action) {
                return RoutingOutcome::effect(AppAction::PostingTemplate(key.clone(), action));
            }
            if crate::pages::posting_templates::widgets::preview_action(state, key, focus.as_ref(), &action) {
                return RoutingOutcome::none();
            }
        }
        if let Page::Accounting(profile) = &router.current {
            if let Some(action) = crate::pages::accounting::widgets::page_action(state, profile, &action) {
                return RoutingOutcome::effect(AppAction::Accounting(action));
            }
        }
        if let Page::Preview(target) = &router.current {
            if state.preview.handle_action(target, &action) {
                return RoutingOutcome::none();
            }
            if matches!(action, ResolvedAction::Keybind(KeybindAction::GoToDefinition)) {
                return crate::pages::accounting::picker::open_ledger_sources(state, grpc, orchestrator, target)
                    .map(RoutingOutcome::effect).unwrap_or_else(RoutingOutcome::none);
            }
        }

        if matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::ToggleGridView
            ))
        ) {
            let Page::Form(path) = &router.current else {
                return RoutingOutcome::none();
            };
            let path = path.clone();
            crate::pages::forms::widgets::toggle_grid(state, grpc, &path);
            return RoutingOutcome::none();
        }

        if let Page::Form(path) = &router.current
            && crate::pages::forms::widgets::blocks_form_action(state, path, &action)
        {
            // Server-facing form operations stay disabled while editing the grid.
            return RoutingOutcome::none();
        }

        if matches!(action, ResolvedAction::Activate(crate::focus_manager::PageButton::Intro(crate::pages::intro::IntroButton::Continue)))
            && matches!(
                &focus,
                Some(FocusTarget::Button(crate::focus_manager::Control::Button(index)))
                    if *index == crate::pages::intro::IntroButton::Continue.into()
            )
            && matches!(&router.current, Page::Intro(page) if page.has_table_number_input())
        {
            return crate::pages::intro::handle_intro_nav(
                &KeybindDefaults::Select,
                orchestrator,
                router,
                state,
            );
        }

        if let ResolvedAction::Activate(button_name) = action {
            let result = match &mut router.current {
                Page::Welcome(page) => page.handle_button(button_name),
                Page::Connections(page) => page.handle_button(button_name),
                Page::Intro(page) => page.handle_button(button_name),
                Page::Auth(page) => page.handle_button(button_name),
                Page::Login(page) => page.handle_button(button_name),
                Page::SshAuth(page) => page.handle_button(button_name),
                Page::Security(page) => page.handle_button(button_name),
                Page::Register(page) => page.handle_button(button_name),
                Page::ChangePassword(page) => page.handle_button(button_name),
                Page::AddValidation(page) => page.handle_button(button_name),
                Page::AddValidationSet(page) => page.handle_button(button_name),
                Page::AddValidationRule(page) => page.handle_button(button_name),
                Page::AddValidationRulePicker(page) => page.handle_button(button_name),
                Page::AddLogic(page) => page.handle_button(button_name),
                Page::AddTable(page) => page.handle_button(button_name),
                Page::Import(page) => page.handle_button(button_name),
                Page::Export(page) => page.handle_button(button_name),
                Page::Admin(page) => page.handle_button(button_name),
                Page::NonAdmin(page) => page.handle_button(button_name),
                Page::Keybindings(page) => page.handle_button(button_name),
                Page::Print(page) => page.handle_button(button_name),
                Page::PrintPreview(page) => page.handle_button(button_name),
                Page::Form(_) | Page::Preview(_) | Page::Accounting(_) | Page::PostingTemplates(_) | Page::PostingTemplate(_) => Ok(PageOutcome::continue_routing()),
            };

            return match result {
                Ok(page_result) => Self::apply_page_result(
                    page_result,
                    state,
                    orchestrator,
                    grpc,
                    router,
                    config,
                    buffer,
                    pane_editors,
                    action_ticket,
                ),
                Err(e) => {
                    tracing::error!("Button error: {}", e);
                    RoutingOutcome::failed()
                }
            };
        }

        if matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggle
            ))
        ) {
            if let Page::AddLogic(page) = &mut router.current {
                crate::picker::logic::toggle_add_logic_dependency_picker(state, orchestrator, page);
                return RoutingOutcome::none();
            }

            if let Page::Form(path) = &router.current {
                crate::picker::logic::toggle_form_picker(
                    state,
                    orchestrator,
                    grpc,
                    path,
                    crate::picker::FormPickerSearchScope::ProfileWide,
                    None,
                );
                return RoutingOutcome::none();
            }

            if let Page::Print(page) = &router.current {
                crate::picker::logic::toggle_print_picker(state, orchestrator, grpc, page);
                return RoutingOutcome::none();
            }

            if let Page::PrintPreview(page) = &router.current {
                crate::picker::logic::toggle_document_picker(
                    state,
                    orchestrator,
                    grpc,
                    page,
                    false,
                );
                return RoutingOutcome::none();
            }
        }

        if matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggleCurrent
            ))
        ) {
            if let Page::AddLogic(page) = &mut router.current {
                crate::picker::logic::toggle_add_logic_dependency_picker(state, orchestrator, page);
                return RoutingOutcome::none();
            }

            if let Page::Form(path) = &router.current {
                crate::picker::logic::toggle_form_picker(
                    state,
                    orchestrator,
                    grpc,
                    path,
                    crate::picker::FormPickerSearchScope::CurrentTable,
                    Some(config.picker.default_order_by.as_str()),
                );
                return RoutingOutcome::none();
            }

            if let Page::Print(page) = &router.current {
                crate::picker::logic::toggle_print_picker(state, orchestrator, grpc, page);
                return RoutingOutcome::none();
            }

            if let Page::PrintPreview(page) = &router.current {
                crate::picker::logic::toggle_document_picker(state, orchestrator, grpc, page, true);
                return RoutingOutcome::none();
            }
        }

        if matches!(action, ResolvedAction::Keybind(KeybindAction::CommandLine(KeybindActionCommand::FormFilter))) {
            if let Page::Form(path) = &router.current {
                let result = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::pages::forms::picker::apply_last_picker_filter(state, grpc, path),
                    )
                });
                state.interaction.command_message = match result {
                    Ok(()) => "Applied form filter".to_string(),
                    Err(error) => format!("Failed to apply form filter: {error}"),
                };
            }
            return RoutingOutcome::none();
        }

        if matches!(action, ResolvedAction::Keybind(KeybindAction::CommandLine(KeybindActionCommand::ToggleFilter))) {
            if let Page::Form(path) = &router.current {
                let path = path.clone();
                if let Some(mut form) = state.form_state_for_path_ref(&path).cloned()
                    && form.active_filter.is_some()
                {
                    if form.has_unsaved_changes() {
                        state.interaction.command_message = "Save or revert unsaved changes first".to_string();
                        return RoutingOutcome::none();
                    }
                    form.active_filter = None;
                    form.filter_position = None;
                    let id = form.id;
                    let result = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(
                        crate::services::ui_service::UiService::load_table_data_by_record_id(grpc, &mut form, id)));
                    match result {
                        Ok(_) => { *state.form_state_for_path(&path).unwrap() = form; }
                        Err(error) => state.interaction.command_message = error.to_string(),
                    }
                } else {
                    crate::pages::forms::search::open(state, buffer, pane_editors, router, orchestrator, &path);
                }
            }
            return RoutingOutcome::none();
        }

        // Normal keybind handling
        let result = match &mut router.current {
            Page::Welcome(page) => page.handle_action(state, focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)), &action),
            Page::Connections(page) => page.handle_action(state, focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)), &action),
            Page::Auth(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::SshAuth(page) => page.handle_action(state, focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)), &action),
            Page::Security(page) => page.handle_action(state, focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)), &action),
            Page::Login(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::Register(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::ChangePassword(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::AddValidation(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::AddValidationSet(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::AddValidationRule(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::AddValidationRulePicker(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::AddLogic(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::AddTable(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::Import(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::Export(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::Admin(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::Keybindings(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::NonAdmin(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::Print(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::PrintPreview(page) => page.handle_action(
                state,
                focus.as_ref().unwrap_or(&FocusTarget::Overlay(crate::focus_manager::Control::Sidebar)),
                &action,
            ),
            Page::Form(path) => {
                if let ResolvedAction::Keybind(command @ (KeybindAction::ResetCalculated
                    | KeybindAction::KeepLedgerAmount | KeybindAction::KeepLedgerDifference)) = &action
                {
                    use crate::pages::forms::scripts::{KeepLedger, keep_ledger_value, reset_value_override};
                    let reset = state.editor_for_path(path).is_some_and(|editor| {
                        let index = editor.current_field();
                        let form = editor.data_provider_mut();
                        !form.is_search && match command {
                            KeybindAction::KeepLedgerAmount => keep_ledger_value(form, index, KeepLedger::Amount),
                            KeybindAction::KeepLedgerDifference => keep_ledger_value(form, index, KeepLedger::Difference),
                            _ => reset_value_override(form, index),
                        }
                    });
                    if reset {
                        let _ = crate::pages::forms::runtime::schedule_full_computed_refresh(grpc, state, path);
                    }
                    return PageOutcome::none();
                }
                if matches!(
                    action,
                    ResolvedAction::Intent(tui_pages::InteractionIntent::Select)
                ) {
                    let applied_suggestion = state.editor_for_path(path).is_some_and(|editor| {
                        if editor.is_suggestions_open() {
                            let _ = editor.apply_suggestion();
                            true
                        } else {
                            false
                        }
                    });

                    if applied_suggestion {
                        crate::pages::forms::logic::handle_canvas_side_effects(
                            state,
                            grpc,
                            path,
                            &CanvasAction::Intent(tui_pages::InteractionIntent::Select),
                        );
                        Ok(PageOutcome::none())
                    } else {
                        Ok(crate::pages::forms::logic::handle_form_action(
                            &action, path, state,
                        ))
                    }
                } else {
                    Ok(crate::pages::forms::logic::handle_form_action(
                        &action, path, state,
                    ))
                }
            }
            _ => Ok(PageOutcome::continue_routing()),
        };

        match result {
            Ok(page_result) => Self::apply_page_result(
                page_result,
                state,
                orchestrator,
                grpc,
                router,
                config,
                buffer,
                pane_editors,
                action_ticket,
            ),
            Err(e) => {
                tracing::error!("Page action error: {}", e);
                RoutingOutcome::failed()
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_page_result(
        page_result: PageOutcome,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        grpc: &mut GrpcClient,
        router: &mut Router,
        config: &Config,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        let mut result = RoutingOutcome {
            routing: page_result.routing,
            effects: Vec::new(),
            execution: page_result.execution,
        };
        for action in page_result.effects {
            let dispatched = Self::dispatch_app_action(
                action, state, orchestrator, grpc, router, config, buffer, pane_editors, action_ticket,
            );
            result.effects.extend(dispatched.effects);
            if !matches!(dispatched.execution, tui_pages::ActionExecution::Completed) {
                result.execution = dispatched.execution;
                break;
            }
        }
        result
    }

    fn dispatch_app_action(
        action: AppAction,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        grpc: &mut GrpcClient,
        router: &mut Router,
        config: &Config,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        action_ticket: tui_pages::ActionTicket,
    ) -> RoutingOutcome<AppAction> {
        if matches!(&action, AppAction::FormSave { .. }) && crate::pages::forms::search::active(state) {
            // Saving the filter-entry form applies its fields as the origin form's filter.
            let Some(session) = state.form_search.clone() else { return RoutingOutcome::none(); };
            let Some(entry) = state.form_editor.get(&session.editor) else { return RoutingOutcome::none(); };
            let constraints = crate::pages::forms::search::constraints(entry.data_provider());
            if constraints.is_empty() {
                state.interaction.command_message = "Fill in filter fields first".to_string();
                return RoutingOutcome::none();
            }
            let Some(origin) = state.form_editor.get(&session.origin_editor) else { return RoutingOutcome::none(); };
            let mut form = origin.data_provider().clone();
            let child_reference_profile = (!constraints.children.is_empty())
                .then(|| entry.data_provider().child_reference_profile.clone());
            let filter = crate::pages::forms::FormFilter { free_query: String::new(), constraints: constraints.must, linked: constraints.linked, children: constraints.children, child_reference_profile, order: None, locked_values: Default::default() };
            let result = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(
                crate::services::ui_service::UiService::apply_form_filter(grpc, &mut form, filter,
                    crate::services::ui_service::FormFilterInitialPosition::First)));
            match result {
                Ok(()) => {
                    let path = format!("{}/{}", form.profile_name, form.table_name);
                    if let Some(origin) = state.form_editor.get_mut(&session.origin_editor) {
                        *origin.data_provider_mut() = form;
                    }
                    crate::pages::forms::search::finish(state, buffer, pane_editors, router, orchestrator);
                    crate::pages::forms::cursor::apply_navigation_cursor(state, &path);
                    let _ = crate::pages::forms::runtime::schedule_full_computed_refresh(grpc, state, &path);
                }
                Err(error) => state.interaction.command_message = error.to_string(),
            }
            return RoutingOutcome::none();
        }
        match action {
            AppAction::Ui(_) => RoutingOutcome::effect(action),
            form_action @ (AppAction::FormSave { .. }
            | AppAction::FormSaveAndChangePosition { .. }
            | AppAction::FormRevert { .. }
            | AppAction::FormRevertAndChangePosition { .. }
            | AppAction::FormChangePosition { .. }
            | AppAction::FormFetchData { .. }
            | AppAction::TriggerDeleteFormRow { .. }
            | AppAction::SaveFormRowVersion { .. }) => {
                let execution = crate::pages::forms::logic::handle_side_effect(
                    state,
                    grpc,
                    orchestrator,
                    form_action,
                    action_ticket,
                );
                RoutingOutcome::none().with_execution(execution)
            }
            AppAction::FormGoToDefinition { path } => {
                crate::pages::forms::definition::go_to_definition(state, &path)
            }
            AppAction::Navigate(_)
            | AppAction::ReplaceCurrentBuffer(_)
            | AppAction::OpenAddValidation { .. }
            | AppAction::OpenAddValidationSet { .. }
            | AppAction::OpenAddValidationRule { .. }
            | AppAction::OpenAddValidationRuleForSet { .. }
            | AppAction::OpenAddTable { .. }
            | AppAction::OpenAddLogic { .. }
            | AppAction::OpenExport { .. }
            | AppAction::NextBuffer
            | AppAction::PreviousBuffer
            | AppAction::ForceQuit
            | AppAction::CloseCurrentBuffer
            | AppAction::DiscardAndCloseCurrentFormRow => RoutingOutcome::effect(action),
            _ => Self::handle_app_action(
                action,
                state,
                orchestrator,
                grpc,
                router,
                config,
                buffer,
                pane_editors,
            )
            .map(RoutingOutcome::effect)
            .unwrap_or_else(RoutingOutcome::none),
        }
    }
}
