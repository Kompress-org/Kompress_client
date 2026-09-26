use crate::buffer::{AppView, BufferState, PaneEditors};
use crate::bottom_panel::commands::{
    CommandExecutionContext, CommandExecutionResult, execute as execute_contextual_command,
};
use crate::config::binds::Config;
use crate::executor::logic::{ActionExecutor, ClientActionLayer};
use crate::focus_manager::{FocusTarget, Focusable, KeyMode, OverlayKind, OverlayPayload};
use crate::interaction::action::{
    KeybindAction, KeybindActionCommand, ResolvedAction,
};
use crate::interaction::actions;
use crate::interaction::command_registry;
use crate::interaction::input_context;
use crate::interaction::routing::handler::{ActionDecider, ActionResolution, PageIdentifier};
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
    ActionContext, ActionOutcome, ActionRouting, CanvasHooks, CommandResolver, CommandResponse,
    KeyChord, ModeId, PageProvider, PageSpec, RuntimeContext, TuiActionHandler, TuiApplication, TuiPages,
};

pub struct ClientTuiApplication;

impl TuiApplication for ClientTuiApplication {
    type View = AppView;
    type Action = ResolvedAction;
    type Control = OverlayKind;
    type Modal = OverlayPayload;
    type Pages = ClientPageProvider;
    type Handler = ClientTuiActionHandler;
    type Hooks = CanvasHooks;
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

        // komp-app parses the application's keybindings; the client supplies
        // the TUI-only canvas preset before handing structured data to tui-pages.
        let keybinding_config = config.keybinding_config()?;

        let mut builder = ClientTuiPages::builder(
            initial_view,
            ClientPageProvider,
            ClientTuiActionHandler::default(),
        )
            .canvas_defaults()
            .canvas_form_editor(0)
            .canvas_textinput_widget(0)
            .canvas_textarea_widget(crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX)
            // Built-in fallback keymap; `[keymap.*]` config layers on top of it.
            .input_registry(actions::builtin_defaults())
            .action_registry(actions::action_registry())
            .action_macros_toml(action_macros_toml)
            .map_err(anyhow::Error::new)?
            .inherit_keybinding(
                key_mode_id(KeyMode::Common),
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
                key_mode_id(KeyMode::General),
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
            )
            .inherit_keybinding(
                key_mode_id(KeyMode::Picker),
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
                key_mode_id(KeyMode::General),
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
            )
            .keybindings_config(keybinding_config)
            .map_err(anyhow::Error::new)?;
        for navigation in tui_pages::NavigationAction::WORKSPACE {
            builder = builder.on_navigation(navigation, navigation.into());
        }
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

fn key_mode_id(mode: KeyMode) -> ModeId {
    ModeId::borrowed(mode.as_str())
}

pub(crate) trait ClientTuiRuntimeState: CanvasWidgetState {
    fn app_state(&self) -> &AppState;
    fn router(&self) -> &Router;
    fn current_focus(&self) -> Option<FocusTarget>;
    fn execute_layer(
        &mut self,
        layer: ClientActionLayer,
        resolution: &ActionResolution,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        focus: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
        action_ticket: tui_pages::ActionTicket,
    ) -> (ActionRouting, tui_pages::ActionExecution);
    fn resolve_command_action(
        &mut self,
        action: ResolvedAction,
        ctx: &ActionContext<ClientTuiApplication>,
        commands: &CommandResolver<ResolvedAction>,
    ) -> ResolvedAction;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ClientPageProvider;

impl<'a> PageProvider<ClientTuiApplication, ClientTuiState<'a>> for ClientPageProvider {
    fn page_spec(
        &self,
        view: &AppView,
        state: &ClientTuiState<'a>,
        focus: Option<&tui_pages::FocusTarget<OverlayKind>>,
    ) -> PageSpec<ClientTuiApplication> {
        client_page_spec(view, state, focus)
    }
}

impl<'a> PageProvider<ClientTuiApplication, ActivePageWidgets<'a>> for ClientPageProvider {
    fn page_spec(
        &self,
        view: &AppView,
        state: &ActivePageWidgets<'a>,
        focus: Option<&tui_pages::FocusTarget<OverlayKind>>,
    ) -> PageSpec<ClientTuiApplication> {
        debug_assert!(state.router.matches_view(view));
        let focus = focus.cloned().map(FocusTarget::from_tui);
        let targets = page_focus_targets(state.router, state.app_state);
        PageSpec::new()
            .focus(tui_focus_builder(targets, state.router, state.app_state))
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
    current_focus: Option<FocusTarget>,
    prepared_resolution: Option<ActionResolution>,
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
        current_focus: Option<FocusTarget>,
    ) -> Self {
        Self {
            app_state,
            router,
            terminal,
            grpc,
            navigation_state,
            config,
            current_focus,
            prepared_resolution: None,
        }
    }

    fn prepare_resolution(
        &mut self,
        action: &ResolvedAction,
        ctx: &ActionContext<ClientTuiApplication>,
        focus_manager: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
    ) -> ActionResolution {
        if let Page::Connections(page) = &mut self.router.current {
            let focus = ctx.focus.clone().map(FocusTarget::from_tui);
            page.remember_selection(focus.as_ref());
        }
        self.current_focus = ctx.focus.clone().map(FocusTarget::from_tui);
        let action = self.resolve_command_action(action.clone(), ctx, commands);
        let focus = ctx.focus.clone().map(FocusTarget::from_tui)
            .unwrap_or(FocusTarget::Button(0));
        let resolution = ActionDecider::resolve(&action, &focus, &PageIdentifier::from(&ctx.current_view));

        if matches!(focus, FocusTarget::CommandBar) {
            let should_close = match &resolution {
                ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb))
                | ActionResolution::PageLogic {
                    action: ResolvedAction::Keybind(kb),
                    ..
                } => !matches!(kb, KeybindAction::CommandLine(_)),
                _ => false,
            };
            if should_close {
                crate::bottom_panel::handler::CommandHandler::close(
                    Some(&focus),
                    self.app_state,
                    focus_manager,
                    commands,
                    self.navigation_state,
                );
            }
        }

        self.prepared_resolution = Some(resolution.clone());
        resolution
    }
}

impl ClientTuiRuntimeState for ClientTuiState<'_> {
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
        resolution: &ActionResolution,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
        focus: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
        action_ticket: tui_pages::ActionTicket,
    ) -> (ActionRouting, tui_pages::ActionExecution) {
        ActionExecutor::execute_layer(
            layer,
            resolution,
            self.app_state,
            focus,
            self.grpc,
            self.router,
            buffer,
            pane_editors,
            self.terminal,
            commands,
            self.navigation_state,
            self.config,
            action_ticket,
        )
    }

    fn resolve_command_action(
        &mut self,
        action: ResolvedAction,
        ctx: &ActionContext<ClientTuiApplication>,
        commands: &CommandResolver<ResolvedAction>,
    ) -> ResolvedAction {
        let is_command_execute =
            matches!(action, ResolvedAction::Intent(tui_pages::InteractionIntent::Select));
        let is_command_bar = matches!(
            ctx.focus,
            Some(tui_pages::FocusTarget::Overlay(OverlayKind::CommandBar))
        );
        if !is_command_execute || !is_command_bar {
            return action;
        }

        let cmd = self.app_state.interaction.command_input.submit();
        let mut context = CommandExecutionContext {
            state: self.app_state,
            grpc: self.grpc,
            current_page: &self.router.current,
        };
        match execute_contextual_command(&cmd, &mut context) {
            CommandExecutionResult::Incomplete => ResolvedAction::Keybind(
                KeybindAction::CommandLine(KeybindActionCommand::CommandIncomplete),
            ),
            CommandExecutionResult::Handled => {
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)
            }
            CommandExecutionResult::Action(action) => action,
            CommandExecutionResult::NotHandled => match commands.process(&cmd) {
                CommandResponse::Execute(action) => action,
                CommandResponse::Incomplete(_) => ResolvedAction::Keybind(
                    KeybindAction::CommandLine(KeybindActionCommand::CommandIncomplete),
                ),
                CommandResponse::Unknown => ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CommandUnknown,
                )),
                CommandResponse::Empty => {
                    ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)
                }
            },
        }
    }
}

impl EventHandler {
    pub fn finish_actions(
        &mut self,
        app_state: &mut AppState,
        router: &mut Router,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        config: &Config,
    ) -> Result<()> {
        while let Some(pending) = self.tui.handler_mut().pending.pop_front() {
            let mut execution = tui_pages::ActionExecution::Completed;
            {
                let mut state = ClientTuiState::new(
                    app_state, router, terminal, grpc, &mut self.navigation_state,
                    config, self.tui.focus.current().map(FocusTarget::from_tui),
                );
                for &layer in ClientTuiActionHandler::layers() {
                    let (routing, result) = state.execute_layer(
                        layer, &pending.resolution, &mut self.tui.buffer, &mut self.pane_editors,
                        &mut self.tui.focus, &mut self.tui.commands, pending.ticket,
                    );
                    execution = result;
                    if routing == ActionRouting::Handled {
                        break;
                    }
                }
            }
            app_state.set_active_editor_instance(self.pane_editors.active(&self.tui.buffer).cloned());
            let mut state = ClientTuiState::new(
                app_state, router, terminal, grpc, &mut self.navigation_state,
                config, self.tui.focus.current().map(FocusTarget::from_tui),
            );
            self.tui.refresh_page(&state);
            if !matches!(execution, tui_pages::ActionExecution::Pending(_)) {
                let succeeded = execution == tui_pages::ActionExecution::Completed
                    && !state.app_state.interaction.should_exit;
                let resume = self.tui.resume_action_macro(pending.ticket, succeeded, &mut state)
                    .map_err(|tui_pages::TuiPagesError::Handler(error)| error)?;
                if matches!(resume, tui_pages::ActionMacroResume::Completed { quit_requested: true }) {
                    state.app_state.interaction.should_exit = true;
                }
            }
        }
        Ok(())
    }
}

include!("event_runtime.rs");
