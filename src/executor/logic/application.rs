impl ActionExecutor {
    fn apply_action(
        action: AppAction,
        state: &mut AppState,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) {
        let role = state.auth_state.role.clone();
        let role = role.as_ref();

        match action {
            AppAction::Ui(_) => unreachable!("UI effects are applied by the runtime"),
            AppAction::Navigate(view) => {
                state.interaction.data_menu.clear();
                Self::navigate_to_view(view, role, buffer, pane_editors, router, orchestrator, state);
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::ReplaceCurrentBuffer(view) => {
                let target_view = normalize_view_for_role(&view, role);
                Self::navigate_buffer(
                    NavigationEvent::ReplaceCurrent(target_view),
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::OpenPreview { kind } => {
                let source_form = match crate::buffer::active_pane_view(buffer) {
                    Some(AppView::Form(path) | AppView::FormBuffer { path, .. }) => {
                        Some(path.clone())
                    }
                    _ => None,
                };
                let target = match (&source_form, crate::buffer::active_pane_view(buffer)) {
                    (Some(path), _) => state
                        .form_state_for_path_ref(path)
                        .and_then(|form| crate::pages::preview::resolve_form(&kind, form)),
                    (None, Some(AppView::Preview { target })) if target.kind == kind => {
                        Some(target.clone())
                    }
                    (None, Some(AppView::Accounting { profile_name })) => {
                        state.accounting.pages.get(profile_name).and_then(|page| page.selected()).and_then(|period| {
                            match crate::pages::preview::provider(&kind) {
                                Some(crate::pages::preview::PreviewProvider::Remote(crate::pages::preview::RemotePreview::Accounting(kind))) =>
                                    Some(crate::pages::accounting::report::target(profile_name, period.id, kind)),
                                _ => None,
                            }
                        })
                    }
                    _ => None,
                };
                let Some(target) = target else {
                    state.interaction.command_message = crate::tr!(
                        "status-current-row-has-no-preview",
                        "kind" => kind
                    );
                    return;
                };

                state.preview.invalidate(Some(target.clone()));
                let view = AppView::Preview {
                    target: target.clone(),
                };

                if state.preview.promote_matching(buffer, pane_editors, &view)
                    || pane_editors.focus_pane_containing(buffer, &view)
                {
                    Self::sync_router_to_active_buffer(state, buffer, pane_editors, router, orchestrator);
                } else if let Some(path) = source_form.as_ref().and_then(|path| {
                    state
                        .form_state_for_path_ref(path)
                        .map(crate::pages::preview::PreviewSource::from_form)
                }) {
                    // Beside the form, through the same machinery the automatic
                    // preview uses: the form keeps its pane and its focus, and
                    // the preview follows the row from here on.
                    state.preview.pin_kind(&target.kind);
                    state.preview.request_row_target(path, Some(target));
                    state.preview.apply_pending(buffer, pane_editors);
                } else {
                    state.preview.suspend();
                    state.preview.apply_pending(buffer, pane_editors);
                    Self::navigate_to_view(view, role, buffer, pane_editors, router, orchestrator, state);
                    Self::sync_active_editor_instance(state, buffer, pane_editors);
                }
            }
            AppAction::OpenAddTable { profile_name } => {
                Self::navigate_to_view(
                    AppView::AddTable { profile_name },
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::OpenAddValidation {
                profile_name,
                table_id,
                table_name,
                target_column,
            } => {
                let target_view = Self::navigate_to_view(
                    AppView::AddValidation {
                        profile_name: profile_name.clone(),
                        table_id,
                        table_name: table_name.clone(),
                        target_column: target_column.clone(),
                    },
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );

                if matches!(target_view, AppView::AddValidation { .. }) {
                    state.pending_validation_fetch =
                        Some((profile_name, table_name, target_column));
                }
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::OpenAddValidationSet { profile_name } => {
                Self::navigate_to_view(
                    AppView::AddValidationSet { profile_name },
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::OpenAddValidationRule {
                profile_name,
                set_local,
                return_to_set,
            } => {
                Self::navigate_to_view(
                    AppView::AddValidationRule {
                        profile_name,
                        set_local,
                        return_to_set,
                    },
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::OpenAddValidationRuleForSet { draft } => {
                let profile_name = draft.profile_name.clone();
                state.pending_validation_set_draft = Some(draft);
                Self::navigate_to_view(
                    AppView::AddValidationRule {
                        profile_name,
                        set_local: true,
                        return_to_set: true,
                    },
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::OpenAddLogic {
                profile_name,
                table_id,
                table_name,
                target_column,
            } => {
                let target_view = Self::navigate_to_view(
                    AppView::AddLogic {
                        profile_name: profile_name.clone(),
                        table_id,
                        table_name: table_name.clone(),
                        target_column,
                    },
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );

                if matches!(target_view, AppView::AddLogic { .. }) {
                    state.pending_table_structure_fetch = Some((profile_name, table_name));
                }
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::OpenImport {
                profile_name,
                table_name,
            } => {
                Self::navigate_to_view(
                    AppView::Import {
                        profile_name,
                        table_name,
                    },
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::OpenExport {
                profile_name,
                table_name,
            } => {
                let target_view = Self::navigate_to_view(
                    AppView::Export {
                        profile_name: profile_name.clone(),
                        table_name: table_name.clone(),
                    },
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );

                if matches!(target_view, AppView::Export { .. }) {
                    if let Page::Export(page) = &mut router.current {
                        page.state.export_directory = state.last_export_path.clone();
                        page.sync_editor_from_state();
                    }
                    state.pending_export_preview_fetch = Some((profile_name, table_name));
                }
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::CloseCurrentBuffer => {
                if let Page::PostingTemplate(key) = &router.current {
                    if state.posting_templates.pages.get(key).is_some_and(|page| page.dirty()) {
                        state.posting_templates.discard = Some(key.clone());
                        orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(crate::dialog::state::DialogData::new(
                            crate::tr!("posting-template-discard-title"), crate::tr!("posting-template-discard-message"),
                            [crate::tr!("posting-template-keep-editing"), crate::tr!("posting-template-discard")], crate::ui::DialogPurpose::DiscardPostingTemplate,
                        )));
                        return;
                    }
                }
                if let Page::Accounting(profile) = &router.current {
                    if state.accounting.pages.get(profile).is_some_and(|page| page.dirty()) {
                        state.accounting.pending_discard = Some(profile.clone());
                        orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(crate::dialog::state::DialogData::new(
                            "Discard accounting draft?", "This accounting form has unsaved changes.",
                            ["Keep editing", "Discard"], crate::ui::DialogPurpose::DiscardAccountingDraft,
                        )));
                        return;
                    }
                }

                let closing_search = crate::pages::forms::search::active(state);
                if Self::active_form_has_unsaved_changes(state, buffer, pane_editors) {
                    Self::show_close_unsaved_buffer_dialog(orchestrator);
                    return;
                }
                if Self::close_active_expanded_form_target(
                    state,
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                ) {
                    Self::sync_active_editor_instance(state, buffer, pane_editors);
                    return;
                }
                if let Some(instance) = pane_editors.active(buffer).cloned() {
                    state.clear_form_editor_diagnostics(&instance);
                }
                Self::navigate_buffer(
                    NavigationEvent::CloseBuffer,
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                    state,
                );
                Self::sync_active_editor_instance(state, buffer, pane_editors);
                if closing_search {
                    crate::pages::forms::search::discard(state);
                }
            }
            AppAction::DiscardAndCloseCurrentFormRow => {
                if let Some(path) = buffer.get_active_view()
                    .and_then(AppView::form_path)
                    .map(str::to_string)
                {
                    state.discard_form_draft_for_current_row(&path);
                }
                if !Self::close_active_expanded_form_target(
                    state,
                    role,
                    buffer,
                    pane_editors,
                    router,
                    orchestrator,
                ) {
                    if let Some(instance) = pane_editors.active(buffer).cloned() {
                        state.clear_form_editor_diagnostics(&instance);
                    }
                    Self::navigate_buffer(
                        NavigationEvent::CloseBuffer,
                        role,
                        buffer,
                        pane_editors,
                        router,
                        orchestrator,
                        state,
                    );
                }
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::NextBuffer => {
                if !Self::switch_expanded_buffer(true, state, role, buffer, pane_editors, router, orchestrator) {
                    Self::navigate_buffer(
                        NavigationEvent::NextBuffer,
                        role,
                        buffer,
                        pane_editors,
                        router,
                        orchestrator,
                        state,
                    );
                }
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::PreviousBuffer => {
                if !Self::switch_expanded_buffer(false, state, role, buffer, pane_editors, router, orchestrator) {
                    Self::navigate_buffer(
                        NavigationEvent::PreviousBuffer,
                        role,
                        buffer,
                        pane_editors,
                        router,
                        orchestrator,
                        state,
                    );
                }
                Self::sync_active_editor_instance(state, buffer, pane_editors);
            }
            AppAction::SplitVertical => {
                Self::split_pane(PaneSplit::Vertical, state, buffer, pane_editors, router, orchestrator);
            }
            AppAction::SplitHorizontal => {
                Self::split_pane(PaneSplit::Horizontal, state, buffer, pane_editors, router, orchestrator);
            }
            AppAction::ClosePane => {
                if pane_editors.close_editor_pane(buffer) {
                    Self::sync_router_to_active_buffer(state, buffer, pane_editors, router, orchestrator);
                } else {
                    state.interaction.command_message = crate::tr!("status-cannot-close-only-pane");
                }
            }
            AppAction::FocusNextPane => {
                if pane_editors.next_editor_pane(buffer) {
                    Self::sync_router_to_active_buffer(state, buffer, pane_editors, router, orchestrator);
                }
            }
            AppAction::FocusPrevPane => {
                if pane_editors.previous_editor_pane(buffer) {
                    Self::sync_router_to_active_buffer(state, buffer, pane_editors, router, orchestrator);
                }
            }
            // A dialog arriving as an effect used to fall into the catch-all
            // below and be discarded, so the press that produced it looked like
            // a no-op. Show it, the same as the direct dispatch path does.
            AppAction::ShowDialog {
                title,
                message,
                buttons,
                purpose,
            } => {
                orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(
                    DialogData {
                        title,
                        message,
                        buttons,
                        purpose: Some(purpose),
                        is_loading: false,
                    },
                ));
            }
            _ => {}
        }
    }

    fn show_close_unsaved_buffer_dialog(orchestrator: &mut ClientFocusManager) {
        orchestrator.apply_client_focus_intent(crate::focus_manager::show_dialog(DialogData::new(
            &crate::tr!("dialog-close-unsaved-buffer-title"),
            &crate::tr!("dialog-close-unsaved-buffer-message"),
            vec![crate::tr!("common-cancel"), crate::tr!("common-discard")],
            crate::ui::handlers::context::DialogPurpose::ConfirmCloseUnsavedBuffer,
        )));
    }

    fn navigate_to_view(
        view: AppView,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
        state: &AppState,
    ) -> AppView {
        let target_view = normalize_view_for_role(&view, role);
        let (_, focus_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(target_view.clone()),
            router,
            buffer,
            pane_editors,
            state,
        );
        pane_editors.sanitize_for_role(buffer, role);
        if let Some(intent) = focus_intent {
            orchestrator.apply_client_focus_intent(intent);
        }
        target_view
    }

    fn navigate_buffer(
        event: NavigationEvent,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
        state: &AppState,
    ) {
        pane_editors.sanitize_for_role(buffer, role);
        let (_, focus_intent) = NavigationCoordinator::navigate(event, router, buffer, pane_editors, state);
        if let Some(intent) = focus_intent {
            orchestrator.apply_client_focus_intent(intent);
        }
    }

    fn close_active_expanded_form_target(
        state: &mut AppState,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) -> bool {
        if crate::pages::forms::search::active(state) {
            return false;
        }
        let Some(active_path) = buffer.get_active_view()
            .and_then(AppView::form_path)
            .map(str::to_string)
        else {
            return false;
        };

        if !state.has_form_drafts_for_path(&active_path) {
            return false;
        }

        Self::switch_expanded_buffer(true, state, role, buffer, pane_editors, router, orchestrator)
    }

    fn switch_expanded_buffer(
        forward: bool,
        state: &mut AppState,
        role: Option<&crate::state::pages::auth::UserRole>,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) -> bool {
        pane_editors.sanitize_for_role(buffer, role);
        let targets = Self::expanded_buffer_targets(state, buffer);
        if targets.len() <= 1 {
            return false;
        }

        let Some(current_index) = targets
            .iter()
            .position(|target| matches!(target, ExpandedBufferTarget::Real { index } if *index == buffer.active_index))
        else {
            return false;
        };
        let next_index = if forward {
            (current_index + 1) % targets.len()
        } else {
            (current_index + targets.len() - 1) % targets.len()
        };
        let Some(target) = targets.get(next_index).cloned() else {
            return false;
        };

        let active_form_path = buffer.get_active_view()
            .and_then(AppView::form_path)
            .map(str::to_string);
        if let Some(path) = active_form_path {
            state.cache_form_draft_for_path(&path);
        }

        match target {
            ExpandedBufferTarget::Real { index } => {
                if index == buffer.active_index {
                    return false;
                }
                buffer.active_index = index;
                pane_editors.sync_editor_pane(buffer);
                Self::sync_router_to_active_buffer(state, buffer, pane_editors, router, orchestrator);
                true
            }
            ExpandedBufferTarget::FormDraft {
                index,
                path,
                position,
            } => {
                if index != buffer.active_index {
                    buffer.active_index = index;
                    pane_editors.sync_editor_pane(buffer);
                    Self::sync_router_to_active_buffer(state, buffer, pane_editors, router, orchestrator);
                }
                if let Some(form_state) = state.form_state_for_path(&path) {
                    form_state.current_position = position;
                    form_state.has_unsaved_changes = false;
                }
                true
            }
        }
    }

    fn expanded_buffer_targets(
        state: &AppState,
        buffer: &BufferState,
    ) -> Vec<ExpandedBufferTarget> {
        let active_layer = buffer
            .history
            .get(buffer.active_index)
            .map(|view| get_view_layer(view))
            .unwrap_or(1);
        let mut targets = Vec::new();

        for (index, view) in buffer.history.iter().enumerate() {
            if get_view_layer(view) != active_layer {
                continue;
            }

            if state.form_search.as_ref().is_some_and(|session| &session.view == view) {
                targets.push(ExpandedBufferTarget::Real { index });
                continue;
            }

            let Some(path) = view.form_path() else {
                targets.push(ExpandedBufferTarget::Real { index });
                continue;
            };

            let form_position = Self::form_position_for_view(state, view);
            let mut positions = state.form_draft_positions_for_path(path);
            if let Some(position) = form_position {
                if !positions.contains(&position) {
                    positions.push(position);
                    positions.sort_unstable();
                }
            }

            if positions.is_empty() {
                targets.push(ExpandedBufferTarget::Real { index });
                continue;
            }

            for position in positions {
                if form_position == Some(position) {
                    targets.push(ExpandedBufferTarget::Real { index });
                } else {
                    targets.push(ExpandedBufferTarget::FormDraft {
                        index,
                        path: path.to_string(),
                        position,
                    });
                }
            }
        }

        targets
    }

    fn form_position_for_view(state: &AppState, view: &AppView) -> Option<u64> {
        match view {
            AppView::Form(path) => state
                .form_state_for_instance_ref(&EditorInstanceId::canonical(path.clone()))
                .map(|form| form.current_position),
            AppView::FormBuffer { path, key } => state
                .form_state_for_instance_ref(&EditorInstanceId::for_pane(
                    path.clone(),
                    tui_pages::PaneId(*key),
                ))
                .map(|form| form.current_position),
            _ => None,
        }
    }

    fn active_form_has_unsaved_changes(state: &AppState, buffer: &BufferState, pane_editors: &PaneEditors) -> bool {
        let Some(active_view) = buffer.get_active_view() else {
            return false;
        };
        if !active_view.is_form() {
            return false;
        }
        pane_editors.active(buffer)
            .and_then(|instance| state.form_state_for_instance_ref(instance))
            .is_some_and(|form| form.has_unsaved_changes())
    }

    fn split_pane(
        split: PaneSplit,
        state: &mut AppState,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) {
        if !matches!(router.current, Page::Form(_) | Page::Accounting(_) | Page::Preview(_) | Page::PostingTemplate(_)) {
            state.interaction.command_message = "Split a form, accounting page or preview buffer".into();
            return;
        }

        if pane_editors.split_editor_pane(buffer, split) {
            if let Some(active_instance) = pane_editors.active(buffer).cloned() {
                let source_instance =
                    state
                        .active_editor_instance
                        .clone()
                        .unwrap_or_else(|| match &router.current {
                            Page::Form(path) => EditorInstanceId::canonical(path.clone()),
                            _ => active_instance.clone(),
                        });
                if !state.clone_form_editor_instance(&source_instance, &active_instance) {
                    state.interaction.command_message = crate::tr!("status-split-editor-failed");
                }
            }
            Self::sync_router_to_active_buffer(state, buffer, pane_editors, router, orchestrator);
        }
    }

    fn sync_router_to_active_buffer(
        state: &mut AppState,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        router: &mut Router,
        orchestrator: &mut ClientFocusManager,
    ) {
        Self::sync_active_editor_instance(state, buffer, pane_editors);
        let view = buffer.get_active_view().cloned().unwrap_or(AppView::Intro);
        let (_, focus_intent) =
            NavigationCoordinator::navigate(NavigationEvent::NavigateTo(view), router, buffer, pane_editors, state);
        if let Some(intent) = focus_intent {
            orchestrator.apply_client_focus_intent(intent);
        }
        Self::sync_active_editor_instance(state, buffer, pane_editors);
    }

    fn sync_active_editor_instance(state: &mut AppState, buffer: &BufferState, pane_editors: &PaneEditors) {
        state.set_active_editor_instance(pane_editors.active(buffer).cloned());
    }

}
