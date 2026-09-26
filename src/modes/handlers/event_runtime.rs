#[cfg(test)]
mod tests {
    use super::{ClientTuiActionHandler, EventHandler};
    use crate::executor::logic::ClientActionLayer;

    #[test]
    fn client_action_layers_keep_specific_owners_before_general_fallbacks() {
        assert_eq!(
            ClientTuiActionHandler::layers(),
            &[
                ClientActionLayer::Canvas,
                ClientActionLayer::CommandBar,
                ClientActionLayer::FindFile,
                ClientActionLayer::Picker,
                ClientActionLayer::Page,
                ClientActionLayer::Intro,
                ClientActionLayer::Focus,
                ClientActionLayer::Application,
            ]
        );
    }

    #[test]
    fn action_macro_names_bind_from_client_config() {
        let config = toml::from_str(
            "[keybindings]\nsaveandexit = [\"ctrl+x\"]\n",
        )
        .unwrap();
        let handler = EventHandler::new(
            &config,
            "[macros]\nsaveandexit = [\"save\", \"exit\"]\n",
        )
        .unwrap();
        // How the macro expands is tui-pages' business; what matters here is
        // that the client's action registry, macro file, and keybinding config
        // line up well enough for the name to reach the live keymap.
        assert_eq!(handler.tui.keys_for_macro("saveandexit"), vec!["Ctrl+x"]);
    }

    #[test]
    fn parse_form_row_command_accepts_bare_number() {
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("5000", true),
            Some(5000)
        );
    }

    #[test]
    fn parse_form_row_command_accepts_optional_colon_prefix() {
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command(":5000", true),
            Some(5000)
        );
    }

    #[test]
    fn parse_form_row_command_rejects_non_numeric_commands() {
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("w", true),
            None
        );
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("5000 extra", true),
            None
        );
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("", true),
            None
        );
    }

    #[test]
    fn parse_form_row_command_requires_colon_when_bare_numbers_are_disabled() {
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("5000", false),
            None
        );
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command(":5000", false),
            Some(5000)
        );
    }

}

impl CanvasWidgetState for ClientTuiState<'_> {
    fn canvas_form_editor_ref(&self, id: usize) -> Option<&dyn CanvasFormEditorHost> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_form_editor_ref(self.app_state, focus.as_ref(), id)
    }

    fn canvas_form_editor(&mut self, id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_form_editor(self.app_state, focus.as_ref(), id)
    }

    fn canvas_textarea_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_textarea_ref(focus.as_ref(), focus_index)
    }

    fn canvas_textarea(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_textarea(focus.as_ref(), focus_index)
    }

    fn canvas_textarea_entered_ref(&self, focus_index: usize) -> Option<&bool> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_textarea_entered_ref(focus.as_ref(), focus_index)
    }

    fn canvas_textarea_entered(&mut self, focus_index: usize) -> Option<&mut bool> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_textarea_entered(focus.as_ref(), focus_index)
    }

    fn canvas_textinput_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextInputHost> {
        self.router
            .current
            .canvas_textinput_ref(self.app_state, focus_index)
    }

    fn canvas_textinput(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextInputHost> {
        self.router
            .current
            .canvas_textinput(self.app_state, focus_index)
    }

    fn canvas_textinput_entered_ref(&self, focus_index: usize) -> Option<&bool> {
        self.router
            .current
            .canvas_textinput_entered_ref(self.app_state, focus_index)
    }

    fn canvas_textinput_entered(&mut self, focus_index: usize) -> Option<&mut bool> {
        self.router
            .current
            .canvas_textinput_entered(self.app_state, focus_index)
    }
}

#[derive(Debug, Default)]
pub struct ClientTuiActionHandler;

impl ClientTuiActionHandler {
    fn layers() -> &'static [ClientActionLayer] {
        &[
            ClientActionLayer::Canvas,
            ClientActionLayer::CommandBar,
            ClientActionLayer::FindFile,
            ClientActionLayer::Picker,
            ClientActionLayer::Page,
            ClientActionLayer::Intro,
            ClientActionLayer::Focus,
            ClientActionLayer::Application,
        ]
    }
}

impl<'a> TuiActionHandler<ClientTuiApplication, ClientTuiState<'a>>
    for ClientTuiActionHandler
{
    type Error = anyhow::Error;
    type Layer = ClientActionLayer;

    fn begin_action(
        &mut self,
        action: &ResolvedAction,
        ctx: &ActionContext<ClientTuiApplication>,
        state: &mut ClientTuiState<'a>,
        runtime: RuntimeContext<'_, ClientTuiApplication>,
    ) -> Result<(), Self::Error> {
        state.prepare_resolution(action, ctx, runtime.focus, runtime.commands);
        Ok(())
    }

    fn action_layers() -> &'static [Self::Layer] {
        Self::layers()
    }

    fn handle_action_layer(
        &mut self,
        layer: Self::Layer,
        _action: &ResolvedAction,
        _ctx: &ActionContext<ClientTuiApplication>,
        state: &mut ClientTuiState<'a>,
        runtime: RuntimeContext<'_, ClientTuiApplication>,
    ) -> Result<ActionOutcome<ClientTuiApplication>, Self::Error> {
        let resolution = state.prepared_resolution.clone()
            .expect("tui-pages prepares an action before dispatching it");
        Ok(state.dispatch_layer(layer, &resolution, runtime))
    }

    fn handle_action(
        &mut self,
        _action: ResolvedAction,
        _ctx: ActionContext<ClientTuiApplication>,
        _state: &mut ClientTuiState<'a>,
        _runtime: RuntimeContext<'_, ClientTuiApplication>,
    ) -> Result<ActionOutcome<ClientTuiApplication>, Self::Error> {
        Ok(ActionOutcome::continue_routing())
    }

    fn handle_text(
        &mut self,
        chord: KeyChord,
        _ctx: ActionContext<ClientTuiApplication>,
        state: &mut ClientTuiState<'a>,
        runtime: RuntimeContext<'_, ClientTuiApplication>,
    ) -> Result<ActionOutcome<ClientTuiApplication>, Self::Error> {
        Ok(state.dispatch_layer(ClientActionLayer::Canvas, &ActionResolution::Type(chord), runtime))
    }

    fn handle_paste(
        &mut self,
        text: &str,
        _ctx: ActionContext<ClientTuiApplication>,
        state: &mut ClientTuiState<'a>,
        runtime: RuntimeContext<'_, ClientTuiApplication>,
    ) -> Result<ActionOutcome<ClientTuiApplication>, Self::Error> {
        let handled = crate::executor::overlay_input::handle_paste(
            text, state.app_state, runtime.focus, runtime.commands,
            state.navigation_state, state.grpc,
        );
        state.current_focus = runtime.focus.current_target();
        Ok(if handled { ActionOutcome::effect(tui_pages::TuiEffect::RefreshPage) }
            else { ActionOutcome::continue_routing() })
    }

}

impl ClientTuiState<'_> {
    fn dispatch_layer(
        &mut self,
        layer: ClientActionLayer,
        resolution: &ActionResolution,
        runtime: RuntimeContext<'_, ClientTuiApplication>,
    ) -> ActionOutcome<ClientTuiApplication> {
        let (routing, execution) = self.execute_layer(
            layer, resolution, runtime.buffer, runtime.focus, runtime.commands,
            runtime.action_ticket,
        );
        self.app_state.set_active_editor_instance(self.pane_editors.active(runtime.buffer).cloned());
        self.current_focus = runtime.focus.current_target();
        let mut effects = Vec::new();
        if routing == ActionRouting::Handled {
            effects.push(tui_pages::TuiEffect::RefreshPage);
        }
        if self.app_state.interaction.should_exit {
            effects.push(tui_pages::TuiEffect::Quit);
        }
        ActionOutcome { routing, effects, execution }
    }
}

fn client_page_spec(
    view: &AppView,
    state: &dyn ClientTuiRuntimeState,
    focus: Option<&tui_pages::FocusTarget<Control>>,
) -> PageSpec<ClientTuiApplication> {
    let targets = page_focus_targets(state.router(), state.app_state());
    let focus = focus.cloned();
    debug_assert!(state.router().matches_view(view));
    PageSpec::new()
        .focus(tui_focus_builder(
            targets,
            state.router(),
            state.app_state(),
        ))
        .modes(mode_stack_for_focus(
            focus.as_ref(),
            state.router(),
            state.app_state(),
        ))
        .accepts_text_input(accepts_text_input(
            focus.as_ref(),
            state.router(),
            state.app_state(),
        ))
}

fn tui_focus_builder(
    targets: Vec<FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> tui_pages::PageFocusBuilder<Control> {
    let mut builder = tui_pages::PageFocusBuilder::new();
    for target in targets {
        match target {
            FocusTarget::Section(section) => {
                let count = section_item_count(router, app_state, section);
                builder = if count > 0 {
                    builder.section_with_items(section, count)
                } else {
                    builder.section(section)
                };
            }
            other => builder = builder.target(other),
        }
    }
    builder
}

fn page_focus_targets(router: &Router, app_state: &AppState) -> Vec<FocusTarget> {
    match &router.current {
        Page::Welcome(state) => state.focus_targets(),
        Page::Connections(state) => state.focus_targets(),
        Page::Intro(state) => state.focus_targets(),
        Page::Auth(state) => {
            state.focus_targets_for_auth(app_state.auth_state.auth_token.is_some())
        }
        Page::Login(state) => state.focus_targets(),
        Page::Register(state) => state.focus_targets(),
        Page::ChangePassword(state) => state.focus_targets(),
        Page::SshAuth(page) => page.focus_targets(),
        Page::Security(page) => page.focus_targets(),
        Page::Admin(state) => state.focus_targets(),
        Page::NonAdmin(state) => state.focus_targets(),
        Page::Print(state) => state.focus_targets(),
        Page::PrintPreview(state) => state.focus_targets(),
        Page::AddValidation(state) => state.focus_targets(),
        Page::AddValidationSet(state) => state.focus_targets(),
        Page::AddValidationRule(state) => state.focus_targets(),
        Page::AddValidationRulePicker(state) => state.focus_targets(),
        Page::AddLogic(state) => state.focus_targets(),
        Page::AddTable(state) => state.focus_targets(),
        Page::Import(state) => state.focus_targets(),
        Page::Export(state) => state.focus_targets(),
        Page::Form(path) => crate::pages::forms::widgets::focus_targets(app_state, path),
        Page::Preview(_) => vec![FocusTarget::Section(0)],
        Page::Accounting(profile) => crate::pages::accounting::widgets::focus_targets(app_state, profile),
    }
}

fn section_item_count(router: &Router, app_state: &AppState, section: usize) -> usize {
    match &router.current {
        Page::Connections(state) => if section == 0 { state.section_len() } else { 0 },
        Page::Admin(state) => match section {
            0 => state.profiles.len(),
            1 => state.get_table_count(app_state),
            2 => state.get_column_count(),
            _ => 0,
        },
        Page::NonAdmin(state) => match section {
            0 => state.profiles.len(),
            _ => 0,
        },
        Page::AddTable(state) => match section {
            0 => state.column_count(),
            1 => state.link_count(),
            2 => state.row_display_candidate_count(),
            _ => 0,
        },
        Page::AddValidation(state) => match section {
            crate::pages::add_validation::state::ADD_VALIDATION_COLUMNS_SECTION => {
                state.state.table_columns.len()
            }
            crate::pages::add_validation::state::ADD_VALIDATION_LIBRARY_SECTION => {
                state.library_item_count()
            }
            crate::pages::add_validation::state::ADD_VALIDATION_PREVIEW_SECTION => {
                state.selected_preview_rule_item_count()
            }
            _ => 0,
        },
        Page::AddValidationSet(state) => match section {
            crate::pages::add_validation_set::state::ADD_VALIDATION_SET_SETS_SECTION => {
                if state.new_set_draft_active {
                    state.draft_rule_item_count()
                } else {
                    state.library_item_count()
                }
            }
            crate::pages::add_validation_set::state::ADD_VALIDATION_SET_PREVIEW_SECTION => {
                if state.new_set_draft_active {
                    0
                } else {
                    state.selected_preview_rule_item_count()
                }
            }
            _ => 0,
        },
        Page::AddValidationRule(state) => match section {
            crate::pages::add_validation_rule::state::ADD_RULE_GUIDE_SECTION => {
                state.guide.rule_count()
            }
            _ => 0,
        },
        Page::AddValidationRulePicker(state) => match section {
            crate::pages::add_validation_rule_picker::state::RULE_MENU_SECTION => {
                state.state.rule_count()
            }
            _ => 0,
        },
        Page::Print(state) => match section {
            section if section == crate::pages::print::state::PrintSection::Templates as usize => {
                state.templates.len()
            }
            section if section == crate::pages::print::state::PrintSection::Targets as usize => {
                state.target_entries.len()
            }
            section if section == crate::pages::print::state::PrintSection::Sources as usize => {
                state.source_options.len()
            }
            _ => 0,
        },
        Page::PrintPreview(_) => 0,
        _ => 0,
    }
}

fn mode_stack_for_focus(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> Vec<ModeId> {
    input_context::mode_stack_for_focus(focus, router, app_state)
}

fn accepts_text_input(focus: Option<&FocusTarget>, router: &Router, app_state: &AppState) -> bool {
    input_context::accepts_text_input(focus, router, app_state)
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[derive(Default)]
    struct NavigationProbe {
        views: Vec<AppView>,
    }

    impl CanvasWidgetState for NavigationProbe {}

    impl PageProvider<ClientTuiApplication, NavigationProbe> for ClientPageProvider {
        fn page_spec(
            &self,
            _view: &AppView,
            _state: &NavigationProbe,
            _focus: Option<&tui_pages::FocusTarget<Control>>,
        ) -> PageSpec<ClientTuiApplication> {
            PageSpec::new()
        }
    }

    impl TuiActionHandler<ClientTuiApplication, NavigationProbe> for ClientTuiActionHandler {
        type Error = anyhow::Error;
        type Layer = ();

        fn handle_action(
            &mut self,
            action: ResolvedAction,
            ctx: ActionContext<ClientTuiApplication>,
            state: &mut NavigationProbe,
            runtime: RuntimeContext<'_, ClientTuiApplication>,
        ) -> Result<ActionOutcome<ClientTuiApplication>, Self::Error> {
            state.views.push(ctx.current_view);
            Ok(self.defer(ActionResolution::GlobalLogic(action), runtime.action_ticket))
        }
    }

    fn macro_runtime() -> ClientTuiPages {
        ClientTuiPages::builder(
            AppView::Login, ClientPageProvider, ClientTuiActionHandler::default(),
        )
            .action_registry(actions::action_registry())
            .action_macros_toml("[macros]\nmove_twice = [\"next_buffer\", \"previous_buffer\"]\n")
            .unwrap()
            .keybindings_toml("[keymap.global]\nmove_twice = [\"x\"]\n")
            .unwrap()
            .build()
    }

    #[test]
    fn macro_continues_with_the_runtime_workspace_after_a_deferred_action() {
        let mut tui = macro_runtime();
        let mut state = NavigationProbe::default();
        tui.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), &mut state).unwrap();
        assert_eq!(state.views, vec![AppView::Login]);
        let pending = tui.handler_mut().pending.pop_front().unwrap();
        assert!(tui.handler_mut().pending.is_empty());

        let mut editors = PaneEditors::default();
        editors.navigate_to(&mut tui.buffer, AppView::Register);
        tui.resume_action_macro(pending.ticket, true, &mut state).unwrap();
        assert_eq!(state.views, vec![AppView::Login, AppView::Register]);
        let last = tui.handler_mut().pending.pop_front().unwrap();
        tui.resume_action_macro(last.ticket, true, &mut state).unwrap();
        assert!(tui.handler_mut().pending.is_empty());
    }

    #[test]
    fn failed_deferred_action_cancels_the_remaining_macro() {
        let mut tui = macro_runtime();
        let mut state = NavigationProbe::default();
        tui.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), &mut state).unwrap();
        let pending = tui.handler_mut().pending.pop_front().unwrap();
        tui.resume_action_macro(pending.ticket, false, &mut state).unwrap();
        assert_eq!(state.views, vec![AppView::Login]);
        assert!(tui.handler_mut().pending.is_empty());
    }
}
