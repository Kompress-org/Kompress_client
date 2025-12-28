// src/action_engine/orchestrator/logic.rs
use crate::action_engine::action_decider::handler::PageIdentifier;
use crate::executor::logic::ActionExecutor;
use crate::action_engine::orchestrator::context::CurrentContext;
use crate::pages::{Page, Router};
use crate::input_pipeline::pipeline::InputPipeline;
use crate::action_engine::action_decider::dispatcher::ActionDispatcher;
use crate::action_engine::action_decider::handler::ActionResolution;
use crate::focus_manager::{FocusManager, FocusTarget};
use crate::focus_manager::Focusable;
use crate::focus_manager::FocusIntent;
use crate::state::app::state::AppState;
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
        // 1. Identify Focus via Priority Matrix
        // Priority: Command Overlay > Search Palette > Dialog > Active Page
        let focus = match self.focus_manager.current() { 
            Some(FocusTarget::CommandBar) => PageIdentifier::Admin,
            Some(FocusTarget::SearchPalette) => PageIdentifier::Admin,
            Some(FocusTarget::DialogButton(_)) => {
                // Dialog is showing, but keep the underlying page identifier
                self.page_identifier_from_router(router)
            }
            // If no overlay, determine from current page
            _ => self.page_identifier_from_router(router),
        };

        let mode_stack = self.resolve_mode_stack(app_state);
        CurrentContext { focus, mode_stack }
    }

    // This defines what pipeline gets as modes we are in
    fn resolve_mode_stack(&self, app_state: &AppState) -> Vec<String> {
        let mut stack = Vec::new();

        // command bar is pushing lobal, general and command
        if matches!(self.focus_manager.current(), Some(FocusTarget::CommandBar)) {
            stack.push("command".to_string());
            stack.push("general".to_string());
            return stack;
        }

        match self.focus_manager.current() {
            Some(FocusTarget::CanvasField(_)) => {
                // Use app_state helper - it checks the editor internally
                if app_state.is_canvas_edit_mode() {
                    stack.push("edit".to_string());
                } else {
                    stack.push("read_only".to_string());
                }
            }
            Some(FocusTarget::Sidebar) => stack.push("sidebar".to_string()),
            Some(FocusTarget::Button(_)) => stack.push("general".to_string()),
            // this is not here cos of the common mode
            // Some(FocusTarget::CommandBar) => stack.push("command".to_string()),
            Some(FocusTarget::SearchPalette) => stack.push("search".to_string()),
            _ => stack.push("general".to_string()),
        }

        stack.push("common".to_string());
        stack.push("global".to_string());

        stack
    }

    // Helper to reduce duplication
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

    pub fn determine_intent(
        &mut self,
        event: KeyEvent,
        state: &AppState,
        pipeline: &mut InputPipeline,
        dispatcher: &ActionDispatcher,
        router: &Router,
        config: &crate::config::binds::config::Config,
    ) -> ActionResolution {
        let context = self.assemble(state, router);
        if matches!(
            self.focus_manager.current(),
            Some(FocusTarget::CommandBar) | Some(FocusTarget::SearchPalette)
        ) {
            debug!("Overlay active: {:?}", self.focus_manager.current());
        }
        let response = pipeline.process(event, context.mode_stack.clone(), config);

        let fallback = FocusTarget::Button("none".into());
        let focus_identity = self.focus_manager.current().unwrap_or(fallback);

        dispatcher.resolve_intent(
            response,
            &focus_identity,
            &context.focus,
        )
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
        }
    }
    
    /// Read-only access for queries
    pub fn focus(&self) -> &FocusManager {
        &self.focus_manager
    }
}
