// src/action_engine/orchestrator/logic.rs

use crate::action_engine::action_decider::dispatcher::ActionDispatcher;
use crate::action_engine::action_decider::handler::ActionResolution;
use crate::action_engine::action_decider::handler::PageIdentifier;
use crate::action_engine::canvas_action::{KeybindAction, KeybindActionCommand, ResolvedAction};
use crate::action_engine::orchestrator::context::CurrentContext;
use crate::focus_manager::FocusIntent;
use crate::focus_manager::KeyMode;
use crate::focus_manager::{FocusManager, FocusTarget};
use crate::navigation::{Page, Router};
use crate::state::app::state::AppState;
use canvas::CanvasAction;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tui_pages::{CommandResolver, CommandResponse, InputPipeline, PipelineResponse};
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

    pub fn assemble(&self, app_state: &AppState, router: &Router) -> CurrentContext {
        let focus = match self.focus_manager.current() {
            Some(FocusTarget::CommandBar) => PageIdentifier::Admin,
            Some(FocusTarget::SearchPalette) => PageIdentifier::Admin,
            Some(FocusTarget::DialogButton(_)) => self.page_identifier_from_router(router),
            _ => self.page_identifier_from_router(router),
        };

        let mode_stack = self.resolve_mode_stack(app_state, router);
        let accepts_text_input = self.accepts_text_input(app_state, router);
        CurrentContext {
            focus,
            mode_stack,
            accepts_text_input,
        }
    }

    fn resolve_mode_stack(&self, app_state: &AppState, router: &Router) -> Vec<String> {
        use crate::focus_manager::target::{KeyMode, ModeHint};

        let hint = self
            .focus_manager
            .current()
            .map(|t| t.mode_hint())
            .unwrap_or(ModeHint::Stack(&[KeyMode::General, KeyMode::Global]));

        match hint {
            ModeHint::Canvas(suffix) => {
                // Check actual editor mode based on current page
                let primary = self.get_editor_mode(app_state, router);
                std::iter::once(primary)
                    .chain(suffix.iter().copied())
                    .map(|m| m.as_str().to_string())
                    .collect()
            }
            ModeHint::Stack(modes) => modes.iter().map(|m| m.as_str().to_string()).collect(),
        }
    }

    fn get_editor_mode(&self, app_state: &AppState, router: &Router) -> KeyMode {
        use crate::focus_manager::target::KeyMode;
        use canvas::AppMode;

        let mode = match &router.current {
            Page::Login(p) => p.editor.mode(),
            Page::Register(p) => p.editor.mode(),
            Page::AddTable(p) => p.editor.mode(),
            Page::AddValidation(p) => p.editor.mode(),
            Page::AddValidationSet(p) => p.editor.mode(),
            Page::AddValidationRule(p) => p.editor.mode(),
            Page::AddLogic(p) => p.input_mode(self.focus_manager.current().as_ref()),
            Page::Form(path) => app_state
                .editor_for_path_ref(path)
                .map(|e| e.mode())
                .unwrap_or(AppMode::ReadOnly),
            _ => AppMode::ReadOnly,
        };

        match mode {
            AppMode::Edit => KeyMode::Ins,
            AppMode::Highlight => KeyMode::Sel,
            _ => KeyMode::Nor,
        }
    }

    fn accepts_text_input(&self, app_state: &AppState, router: &Router) -> bool {
        match self.focus_manager.current() {
            Some(FocusTarget::CommandBar)
            | Some(FocusTarget::FindFilePalette)
            | Some(FocusTarget::Picker)
            | Some(FocusTarget::SearchPalette) => true,
            Some(FocusTarget::CanvasField(_)) | Some(FocusTarget::InternalCanvasField(_)) => {
                matches!(self.get_editor_mode(app_state, router), KeyMode::Ins)
            }
            _ => false,
        }
    }

    fn page_identifier_from_router(&self, router: &Router) -> PageIdentifier {
        match &router.current {
            Page::Intro(_) => PageIdentifier::Intro,
            Page::Login(_) => PageIdentifier::Login,
            Page::Register(_) => PageIdentifier::Register,
            Page::Admin(_) => PageIdentifier::Admin,
            Page::NonAdmin(_) => PageIdentifier::NonAdmin,
            Page::AddValidation(_) => PageIdentifier::AddValidation,
            Page::AddValidationSet(_) => PageIdentifier::AddValidationSet,
            Page::AddValidationRule(_) => PageIdentifier::AddValidationRule,
            Page::AddValidationRulePicker(_) => PageIdentifier::AddValidationRulePicker,
            Page::AddLogic(_) => PageIdentifier::AddLogic,
            Page::AddTable(_) => PageIdentifier::AddTable,
            Page::Form(path) => PageIdentifier::Form(path.clone()),
        }
    }

    /// Main entry point - determines intent from keyboard input
    #[allow(clippy::too_many_arguments)]
    pub fn determine_intent(
        &mut self,
        event: KeyEvent,
        state: &AppState,
        input_pipeline: &mut InputPipeline<ResolvedAction>,
        command_pipeline: &mut CommandResolver<ResolvedAction>,
        dispatcher: &ActionDispatcher,
        router: &Router,
    ) -> ActionResolution {
        let context = self.assemble(state, router);
        let current_focus = self.focus_manager.current();
        tracing::info!(target: "ui_focus", "ORCHESTRATOR: Entry focus: {:?}", current_focus);

        if matches!(
            current_focus,
            Some(FocusTarget::CommandBar) | Some(FocusTarget::SearchPalette)
        ) {
            debug!("Overlay active: {:?}", current_focus);
        }

        // Run through InputPipeline (keybind resolution)
        let pipeline_response = input_pipeline.process(
            event,
            &context.mode_stack,
            context.accepts_text_input,
        );
        let pipeline_response =
            self.map_canvas_text_input(pipeline_response, event, context.accepts_text_input);

        // Check if this is CommandExecute - if so, intercept and resolve via CommandPipeline
        let resolved_action =
            self.maybe_resolve_command(&pipeline_response, state, command_pipeline);

        // Use the resolved action (either from intercept or original)
        let final_response = match resolved_action {
            Some(action) => PipelineResponse::Execute(action),
            None => pipeline_response,
        };

        // Route through ActionDecider
        let fallback = FocusTarget::Button(0);
        let focus_identity = self.focus_manager.current().unwrap_or(fallback);

        let res = dispatcher.resolve_intent(final_response, &focus_identity, &context.focus);
        tracing::info!(target: "ui_focus", "ORCHESTRATOR: Resolved to: {:?}", res);
        res
    }

    /// Intercepts CommandExecute and resolves the command via CommandPipeline
    fn map_canvas_text_input(
        &self,
        response: PipelineResponse<ResolvedAction>,
        event: KeyEvent,
        accepts_text_input: bool,
    ) -> PipelineResponse<ResolvedAction> {
        if !accepts_text_input
            || !matches!(response, PipelineResponse::Type(_))
            || !matches!(
                self.focus_manager.current(),
                Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_))
            )
        {
            return response;
        }

        let is_plain_char = event.modifiers.is_empty() || event.modifiers == KeyModifiers::SHIFT;
        match event.code {
            KeyCode::Char(c) if is_plain_char => {
                PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::InsertChar(c)))
            }
            _ => response,
        }
    }

    /// Intercepts CommandExecute and resolves the command via CommandPipeline
    fn maybe_resolve_command(
        &self,
        response: &PipelineResponse<ResolvedAction>,
        state: &AppState,
        command_pipeline: &mut CommandResolver<ResolvedAction>,
    ) -> Option<ResolvedAction> {
        if matches!(
            self.focus_manager.current(),
            Some(FocusTarget::FindFilePalette)
        ) {
            return None;
        }

        let is_command_execute = matches!(
            response,
            PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::CommandExecute
            )))
        );

        if !is_command_execute {
            return None;
        }

        let cmd = state.interaction.command_input.text().trim();
        debug!("Intercepted CommandExecute, resolving '{}'", cmd);

        match command_pipeline.process(cmd) {
            CommandResponse::Execute(action) => {
                debug!("Command '{}' resolved to {:?}", cmd, action);
                Some(action)
            }
            CommandResponse::Incomplete(hints) => {
                debug!("Command '{}' is incomplete, {} hints", cmd, hints.len());
                Some(ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CommandIncomplete,
                )))
            }
            CommandResponse::Unknown => {
                debug!("Command '{}' is unknown", cmd);
                Some(ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CommandUnknown,
                )))
            }
            CommandResponse::Empty => {
                debug!("Command is empty, just close");
                Some(ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::ExitCommandMode,
                )))
            }
        }
    }

    /// The ONLY place FocusManager is mutated
    pub fn apply_focus_intent(&mut self, intent: FocusIntent) {
        self.focus_manager.apply_focus_intent(intent);
    }

    pub fn focus(&self) -> &FocusManager {
        &self.focus_manager
    }
}

impl Default for InputOrchestrator {
    fn default() -> Self {
        Self::new()
    }
}
