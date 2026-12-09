use crate::buffer::{AppView, BufferState, PaneEditors};
use crate::config::binds::Config;
use crate::executor::logic::{ActionExecutor, ClientActionLayer};
use crate::focus_manager::{Control, FocusManagerExt, FocusTarget, OverlayPayload};
use crate::interaction::action::ResolvedAction;
use crate::interaction::actions;
use crate::interaction::command_registry;
use crate::interaction::input_context;
use crate::modes::general::command_navigation::NavigationState;
use crate::navigation::{Page, Router};
use crate::pages::forms::ReferenceSuggestionResult;
use crate::pages::widgets::{ActivePageWidgets, PageCanvasWidgets};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::tui::terminal::TerminalCore;
use anyhow::Result;
use tokio::sync::mpsc;
use tokio::sync::mpsc::unbounded_channel;
use tui_pages::canvas::{
    CanvasFormEditorHost, CanvasTextAreaHost, CanvasTextInputHost, CanvasWidgetState,
};
use tui_pages::{
    ActionContext, ActionOutcome, ActionRouting, CanvasHooks, CommandResolver, KeyChord, ModeId,
    PageProvider, PageSpec, RuntimeContext, TuiActionHandler, TuiApplication, TuiPages,
};

pub struct ClientTuiApplication;

impl TuiApplication for ClientTuiApplication {
    type View = AppView;
    type Action = ResolvedAction;
    type Control = Control;
    type Modal = OverlayPayload;
    type Pages = ClientPageProvider;
    type Handler = ClientTuiActionHandler;
    type Hooks = CanvasHooks;
    type PaneState = ();
}

pub type ClientTuiPages = TuiPages<ClientTuiApplication>;

pub struct EventHandler {
    pub tui: ClientTuiPages,
    pub pane_editors: PaneEditors,
    pub navigation_state: NavigationState,
    pub autocomplete_result_sender: mpsc::UnboundedSender<ReferenceSuggestionResult>,
    pub autocomplete_result_receiver: mpsc::UnboundedReceiver<ReferenceSuggestionResult>,
}

impl EventHandler {
    pub fn new(config: &Config, action_macros_toml: &str) -> Result<Self> {
        Self::with_initial_view(config, action_macros_toml, AppView::Login)
    }

    pub fn with_initial_view(
        config: &Config,
        action_macros_toml: &str,
        initial_view: AppView,
    ) -> Result<Self> {
        let (autocomplete_tx, autocomplete_rx) = unbounded_channel();

        // kompress-app parses the application's keybindings; the client supplies
        // the TUI-only canvas preset before handing structured data to tui-pages.
        let keybinding_config = config.keybinding_config()?;
        let exit_inheritance = actions::exit_inheritance();

        let mut builder = ClientTuiPages::builder(
            initial_view,
            ClientPageProvider,
            ClientTuiActionHandler::default(),
        )
        .canvas_defaults()
        .canvas_form_editor(crate::focus_manager::FORM_EDITOR)
        .canvas_textinput_widget(crate::focus_manager::GRID_INPUT)
        .canvas_textarea_widget(crate::focus_manager::SCRIPT_EDITOR)
        // Built-in fallback keymap; `[keymap.*]` config layers on top of it.
        .input_registry(actions::builtin_defaults(
            config.editor.keybinding_mode.navigation_preset(),
        )?)
        .action_registry(actions::action_registry())
        .action_macros_toml(action_macros_toml)
        .map_err(anyhow::Error::new)?
        .inherit_keybinding(
            exit_inheritance.target_mode,
            exit_inheritance.target_action,
            exit_inheritance.source_mode,
            exit_inheritance.source_action,
        )
        .keybindings_config(keybinding_config)
        .map_err(anyhow::Error::new)?;
        for navigation in tui_pages::NavigationAction::WORKSPACE {
            builder = builder.on_navigation(navigation, navigation.into());
        }
        builder = builder.on_navigation(
            tui_pages::NavigationAction::Activate,
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        );
        let mut tui = builder.build();
        tui.commands = command_registry::build_resolver(config, 400);

        // Surface keybinding conflicts / overrides as warnings (replaces the old
        // `log_binding_conflicts`).
        if let Some(report) = tui.take_keybinding_report() {
            for notice in report.notices() {
                tracing::warn!("keybinding: {notice}");
            }
        }

        Ok(EventHandler {
            tui,
            pane_editors: PaneEditors::default(),
            navigation_state: NavigationState::new(),
            autocomplete_result_sender: autocomplete_tx,
            autocomplete_result_receiver: autocomplete_rx,
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ClientPageProvider;

impl<'a> PageProvider<ClientTuiApplication, ClientTuiState<'a>> for ClientPageProvider {
    fn page_spec(
        &self,
        view: &AppView,
        state: &ClientTuiState<'a>,
        focus: Option<&tui_pages::FocusTarget<Control>>,
    ) -> PageSpec<ClientTuiApplication> {
        client_page_spec(view, state, focus)
    }
}

impl<'a> PageProvider<ClientTuiApplication, ActivePageWidgets<'a>> for ClientPageProvider {
    fn page_spec(
        &self,
        view: &AppView,
        state: &ActivePageWidgets<'a>,
        focus: Option<&tui_pages::FocusTarget<Control>>,
    ) -> PageSpec<ClientTuiApplication> {
        debug_assert!(state.router.matches_view(view));
        let focus = if matches!(focus, Some(FocusTarget::ModalItem(_))) {
            state.focus.clone().or_else(|| focus.cloned())
        } else {
            focus.cloned()
        };
        state
            .router
            .current
            .page_spec(state.app_state)
            .modes(mode_stack_for_focus(
                focus.as_ref(),
                state.router,
                state.app_state,
            ))
            .accepts_text_input(accepts_text_input(
                focus.as_ref(),
                state.router,
                state.app_state,
            ))
    }
}

pub struct ClientTuiState<'a> {
    app_state: &'a mut AppState,
    router: &'a mut Router,
    terminal: &'a mut TerminalCore,
    grpc: &'a mut GrpcClient,
    navigation_state: &'a mut NavigationState,
    config: &'a Config,
    pane_editors: &'a mut PaneEditors,
    current_focus: Option<FocusTarget>,
}

impl<'a> ClientTuiState<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app_state: &'a mut AppState,
        router: &'a mut Router,
        terminal: &'a mut TerminalCore,
        grpc: &'a mut GrpcClient,
        navigation_state: &'a mut NavigationState,
        config: &'a Config,
        pane_editors: &'a mut PaneEditors,
        current_focus: Option<FocusTarget>,
    ) -> Self {
        Self {
            app_state,
            router,
            terminal,
            grpc,
            navigation_state,
            config,
            pane_editors,
            current_focus,
        }
    }

    fn prepare_action(
        &mut self,
        ctx: &ActionContext<ClientTuiApplication>,
        focus_manager: &tui_pages::FocusManager<Control, OverlayPayload>,
    ) {
        if let Page::Connections(page) = &mut self.router.current {
            let focus = ctx.focus.clone();
            page.remember_selection(focus.as_ref());
        }
        self.current_focus = focus_manager.current_target();
    }
}

impl ClientTuiState<'_> {
    fn app_state(&self) -> &AppState {
        self.app_state
    }

    fn router(&self) -> &Router {
        self.router
    }

    fn current_focus(&self) -> Option<FocusTarget> {
        self.current_focus.clone()
    }

    fn execute_layer(
        &mut self,
        layer: ClientActionLayer,
        action: &ResolvedAction,
        buffer: &mut BufferState,
        focus: &mut tui_pages::FocusManager<Control, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
        action_ticket: tui_pages::ActionTicket,
    ) -> ActionOutcome<ClientTuiApplication> {
        ActionExecutor::execute_layer(
            layer,
            action,
            self.app_state,
            focus,
            self.grpc,
            self.router,
            buffer,
            self.pane_editors,
            self.terminal,
            commands,
            self.navigation_state,
            self.config,
            action_ticket,
        )
    }
}

include!("event_runtime.rs");
