// src/action_engine/orchestrator/logic.rs

use crate::action_engine::action_decider::handler::PageIdentifier;
use crate::action_engine::orchestrator::context::CurrentContext;
use crate::action_engine::canvas_action::{ResolvedAction, KeybindAction, KeybindActionCommand};
use crate::pages::{Page, Router};
use crate::input_pipeline::pipeline::InputPipeline;
use crate::input_pipeline::response::PipelineResponse;
use crate::command_pipeline::resolver::CommandResolver;
use crate::command_pipeline::response::CommandResponse;
use crate::action_engine::action_decider::dispatcher::ActionDispatcher;
use crate::action_engine::action_decider::handler::ActionResolution;
use crate::focus_manager::{FocusManager, FocusTarget};
use crate::focus_manager::Focusable;
use crate::focus_manager::FocusIntent;
use crate::state::app::state::AppState;
use crate::config::binds::config::Config;
use canvas::AppMode;
use crossterm::event::KeyEvent;
use tracing::debug;

pub struct InputOrchestrator {
    pub focus_manager: FocusManager,
}

impl InputOrchestrator {
    pub fn new() -> Self {
        Self {
            focus_manager: FocusManager::new(),
        }
    }

    pub fn assemble(
        &self,
        app_state: &AppState,
        router: &Router,
    ) -> CurrentContext {
        let focus = match self.focus_manager.current() {
            Some(FocusTarget::CommandBar) => PageIdentifier::Admin,
            Some(FocusTarget::SearchPalette) => PageIdentifier::Admin,
            Some(FocusTarget::DialogButton(_)) => {
                self.page_identifier_from_router(router)
            }
            _ => self.page_identifier_from_router(router),
        };

        let mode_stack = self.resolve_mode_stack(app_state);
        CurrentContext { focus, mode_stack }
    }

    fn resolve_mode_stack(&self, app_state: &AppState) -> Vec<String> {
        let mut stack = Vec::new();

        if matches!(self.focus_manager.current(), Some(FocusTarget::CommandBar)) {
            stack.push("command".to_string());
            stack.push("general".to_string());
            return stack;
        }

        match self.focus_manager.current() {
            Some(FocusTarget::CanvasField(_)) => {
                if app_state.is_canvas_edit_mode() {
                    stack.push("edit".to_string());
                } else {
                    stack.push("read_only".to_string());
                }
            }
            Some(FocusTarget::Sidebar) => stack.push("sidebar".to_string()),
            Some(FocusTarget::Button(_)) => stack.push("general".to_string()),
            Some(FocusTarget::SearchPalette) => stack.push("search".to_string()),
            _ => stack.push("general".to_string()),
        }

        stack.push("common".to_string());
        stack.push("global".to_string());

        stack
    }

    fn page_identifier_from_router(&self, router: &Router) -> PageIdentifier {
        match &router.current {
            Page::Intro(_) => PageIdentifier::Intro,
            Page::Login(_) => PageIdentifier::Login,
            Page::Register(_) => PageIdentifier::Register,
            Page::Admin(_) => PageIdentifier::Admin,
            Page::AddLogic(_) => PageIdentifier::AddLogic,
            Page::AddTable(_) => PageIdentifier::AddTable,
            Page::Form(path) => PageIdentifier::Form(path.clone()),
        }
    }

    /// Main entry point - determines intent from keyboard input
    /// This is where we intercept CommandExecute and route through CommandPipeline
    pub fn determine_intent(
        &mut self,
        event: KeyEvent,
        state: &AppState,
        input_pipeline: &mut InputPipeline,
        command_pipeline: &mut CommandResolver,
        dispatcher: &ActionDispatcher,
        router: &Router,
        config: &Config,
    ) -> ActionResolution {
        let context = self.assemble(state, router);
        
        if matches!(
            self.focus_manager.current(),
            Some(FocusTarget::CommandBar) | Some(FocusTarget::SearchPalette)
        ) {
            debug!("Overlay active: {:?}", self.focus_manager.current());
        }

        // Step 1: Run through InputPipeline (keybind resolution)
        let pipeline_response = input_pipeline.process(event, context.mode_stack.clone(), config);

        // Step 2: Check if this is CommandExecute - if so, intercept and resolve via CommandPipeline
        let resolved_action = self.maybe_resolve_command(
            &pipeline_response,
            state,
            command_pipeline,
            config,
        );

        // Step 3: Use the resolved action (either from intercept or original)
        let final_response = match resolved_action {
            Some(action) => PipelineResponse::Execute(action),
            None => pipeline_response,
        };

        // Step 4: Route through ActionDecider
        let fallback = FocusTarget::Button("none".into());
        let focus_identity = self.focus_manager.current().unwrap_or(fallback);

        dispatcher.resolve_intent(
            final_response,
            &focus_identity,
            &context.focus,
        )
    }

    /// Intercepts CommandExecute and resolves the command via CommandPipeline
    /// Returns Some(ResolvedAction) if command was resolved, None otherwise
    fn maybe_resolve_command(
        &self,
        response: &PipelineResponse,
        state: &AppState,
        command_pipeline: &mut CommandResolver,
        config: &Config,
    ) -> Option<ResolvedAction> {
        // Only intercept CommandExecute
        let is_command_execute = matches!(
            response,
            PipelineResponse::Execute(ResolvedAction::Keybind(
                KeybindAction::CommandLine(KeybindActionCommand::CommandExecute)
            ))
        );

        if !is_command_execute {
            return None;
        }

        let cmd = state.interaction.command_input.trim();
        debug!("Intercepted CommandExecute, resolving '{}'", cmd);

        match command_pipeline.process(cmd, config) {
            CommandResponse::Execute(action) => {
                debug!("Command '{}' resolved to {:?}", cmd, action);
                Some(action)
            }
            CommandResponse::Incomplete(hints) => {
                debug!("Command '{}' is incomplete, {} hints", cmd, hints.len());
                // Return a special action to show hints (or handle in executor minimally)
                Some(ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CommandIncomplete
                )))
            }
            CommandResponse::Unknown => {
                debug!("Command '{}' is unknown", cmd);
                Some(ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CommandUnknown
                )))
            }
            CommandResponse::Empty => {
                debug!("Command is empty, just close");
                Some(ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::ExitCommandMode
                )))
            }
        }
    }

    /// The ONLY place FocusManager is mutated
    pub fn apply_focus_intent(&mut self, intent: FocusIntent) {
        match intent {
            FocusIntent::Next => self.focus_manager.next(),
            FocusIntent::Prev => self.focus_manager.prev(),
            FocusIntent::SetFocus(target) => self.focus_manager.set_focus(target),
            FocusIntent::RegisterPage(targets) => self.focus_manager.register_page(targets),
            FocusIntent::OpenCommandBar => self.focus_manager.open_command_bar(),
            FocusIntent::CloseCommandBar => self.focus_manager.close_command_bar(),
            FocusIntent::OpenSearch => self.focus_manager.open_search(),
            FocusIntent::CloseSearch => self.focus_manager.close_search(),
            FocusIntent::ShowDialog(buttons) => self.focus_manager.show_dialog(buttons),
            FocusIntent::HideDialog => self.focus_manager.hide_dialog(),
            FocusIntent::ClearOverlay => self.focus_manager.clear_overlay(),
            FocusIntent::FindPalette => self.focus_manager.toggle_find_file_palette(),
        }
    }

    pub fn focus(&self) -> &FocusManager {
        &self.focus_manager
    }
}
