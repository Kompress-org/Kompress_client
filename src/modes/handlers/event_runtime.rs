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
    fn canvas_form_editor_ref(&self, id: tui_pages::ComponentId) -> Option<&dyn CanvasFormEditorHost> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_form_editor_ref(self.app_state, focus.as_ref(), id)
    }

    fn canvas_form_editor(&mut self, id: tui_pages::ComponentId) -> Option<&mut dyn CanvasFormEditorHost> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_form_editor(self.app_state, focus.as_ref(), id)
    }

    fn canvas_textarea_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_textarea_ref(focus.as_ref(), focus_index)
    }

    fn canvas_textarea(&mut self, focus_index: tui_pages::ComponentId) -> Option<&mut dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_textarea(focus.as_ref(), focus_index)
    }

    fn canvas_textarea_entered_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&bool> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_textarea_entered_ref(focus.as_ref(), focus_index)
    }

    fn canvas_textarea_entered(&mut self, focus_index: tui_pages::ComponentId) -> Option<&mut bool> {
        let focus = self.current_focus();
        self.router
            .current
            .canvas_textarea_entered(focus.as_ref(), focus_index)
    }

    fn canvas_textinput_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&dyn CanvasTextInputHost> {
        self.router
            .current
            .canvas_textinput_ref(self.app_state, focus_index)
    }

    fn canvas_textinput(&mut self, focus_index: tui_pages::ComponentId) -> Option<&mut dyn CanvasTextInputHost> {
        self.router
            .current
            .canvas_textinput(self.app_state, focus_index)
    }

    fn canvas_textinput_entered_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&bool> {
        self.router
            .current
            .canvas_textinput_entered_ref(self.app_state, focus_index)
    }

    fn canvas_textinput_entered(&mut self, focus_index: tui_pages::ComponentId) -> Option<&mut bool> {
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

    fn is_activation_action(action: &ResolvedAction) -> bool {
        matches!(action, ResolvedAction::Intent(tui_pages::InteractionIntent::Select))
    }

    fn begin_action(
        &mut self,
        action: &ResolvedAction,
        ctx: &ActionContext<ClientTuiApplication>,
        state: &mut ClientTuiState<'a>,
        runtime: RuntimeContext<'_, ClientTuiApplication>,
    ) -> Result<(), Self::Error> {
        state.prepare_action(action, ctx, runtime.focus, runtime.commands);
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
        let action = state.prepared_action.clone()
            .expect("tui-pages prepares an action before dispatching it");
        Ok(state.dispatch_layer(layer, &action, runtime))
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
        let intent = ActionExecutor::route_type(
            chord, state.app_state, runtime.focus, state.router, state.grpc,
            runtime.commands, state.navigation_state,
        );
        state.current_focus = runtime.focus.current_target();
        Ok(match intent {
            Some(intent) => ActionOutcome::effect(tui_pages::TuiEffect::Focus(intent)),
            None => ActionOutcome::none(),
        })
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
        action: &ResolvedAction,
        runtime: RuntimeContext<'_, ClientTuiApplication>,
    ) -> ActionOutcome<ClientTuiApplication> {
        let mut outcome = self.execute_layer(
            layer, action, runtime.buffer, runtime.focus, runtime.commands,
            runtime.action_ticket,
        );
        self.app_state.set_active_editor_instance(self.pane_editors.active(runtime.buffer).cloned());
        self.current_focus = runtime.focus.current_target();
        if outcome.routing == ActionRouting::Handled {
            // State mutations can change section counts before a focus effect.
            outcome.effects.insert(0, tui_pages::TuiEffect::RefreshPage);
            outcome.effects.push(tui_pages::TuiEffect::RefreshPage);
        }
        if self.app_state.interaction.should_exit {
            outcome.effects.push(tui_pages::TuiEffect::Quit);
        }
        outcome
    }
}

fn client_page_spec(
    view: &AppView,
    state: &ClientTuiState<'_>,
    focus: Option<&FocusTarget>,
) -> PageSpec<ClientTuiApplication> {
    debug_assert!(state.router().matches_view(view));
    let focus = if matches!(focus, Some(FocusTarget::ModalItem(_))) {
        state.current_focus().or_else(|| focus.cloned())
    } else { focus.cloned() };
    state.router().current.page_spec(state.app_state())
        .modes(mode_stack_for_focus(focus.as_ref(), state.router(), state.app_state()))
        .accepts_text_input(accepts_text_input(focus.as_ref(), state.router(), state.app_state()))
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
        pending: Option<tui_pages::ActionTicket>,
        suspend: bool,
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
            _action: ResolvedAction,
            ctx: ActionContext<ClientTuiApplication>,
            state: &mut NavigationProbe,
            runtime: RuntimeContext<'_, ClientTuiApplication>,
        ) -> Result<ActionOutcome<ClientTuiApplication>, Self::Error> {
            state.views.push(ctx.current_view);
            if state.views.len() == 1 {
                PaneEditors::default().navigate_to(runtime.buffer, AppView::Register);
                if state.suspend {
                    state.pending = Some(runtime.action_ticket);
                    return Ok(ActionOutcome::pending(runtime.action_ticket));
                }
            }
            Ok(ActionOutcome::effect(tui_pages::TuiEffect::RefreshPage))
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
    fn synchronous_macro_observes_workspace_changes_immediately() {
        let mut tui = macro_runtime();
        let mut state = NavigationProbe::default();
        tui.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), &mut state).unwrap();
        assert_eq!(state.views, vec![AppView::Login, AppView::Register]);
        assert_eq!(tui.current_view(), &AppView::Register);
        assert!(state.pending.is_none());
    }

    #[test]
    fn asynchronous_macro_resumes_against_the_updated_workspace() {
        let mut tui = macro_runtime();
        let mut state = NavigationProbe { suspend: true, ..Default::default() };
        tui.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), &mut state).unwrap();
        assert_eq!(state.views, vec![AppView::Login]);
        tui.resume_action_macro(state.pending.take().unwrap(), true, &mut state).unwrap();
        assert_eq!(state.views, vec![AppView::Login, AppView::Register]);
    }

    #[test]
    fn failed_asynchronous_action_cancels_the_remaining_macro() {
        let mut tui = macro_runtime();
        let mut state = NavigationProbe { suspend: true, ..Default::default() };
        tui.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), &mut state).unwrap();
        tui.resume_action_macro(state.pending.take().unwrap(), false, &mut state).unwrap();
        assert_eq!(state.views, vec![AppView::Login]);
    }
}
