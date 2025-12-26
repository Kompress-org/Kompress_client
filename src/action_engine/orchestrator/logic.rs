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
use crate::state::app::state::AppState;
use crossterm::event::KeyEvent;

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
        command_mode_active: bool,
        router: &Router,
    ) -> CurrentContext {
        // 1. Identify Focus via Priority Matrix
        // Priority: Command Overlay > Search Palette > Dialog > Active Page
        let focus = match (
            command_mode_active,
            app_state.ui.show_search_palette,
            app_state.ui.dialog.dialog_show,
            &router.current,
        ) {
            (true, _, _, _) => PageIdentifier::Admin, // Placeholder for CommandOverlay
            (_, true, _, _) => PageIdentifier::Admin, // Placeholder for SearchOverlay
            (_, _, true, _) => PageIdentifier::Admin, // Placeholder for DialogFocus
            (_, _, _, Page::Intro(_)) => PageIdentifier::Intro,
            (_, _, _, Page::Login(_)) => PageIdentifier::Login,
            (_, _, _, Page::Register(_)) => PageIdentifier::Register,
            (_, _, _, Page::Admin(_)) => PageIdentifier::Admin,
            (_, _, _, Page::AddLogic(_)) => PageIdentifier::AddLogic,
            (_, _, _, Page::AddTable(_)) => PageIdentifier::AddTable,
            (_, _, _, Page::Form(path)) => PageIdentifier::Form(path.clone()),
        };

        // 2. Build Mode Stack based on the determined focus and internal state
        let mode_stack = self.resolve_mode_stack(app_state, command_mode_active);

        CurrentContext { focus, mode_stack }
    }

fn resolve_mode_stack(&self, app_state: &AppState, cmd_active: bool) -> Vec<String> {
        let mut stack = Vec::new();

        if cmd_active {
            stack.push("command".to_string());
        }

        // Primary Mode selection - Aligned with config.toml
        match self.focus_manager.current() {
            // Use wildcard match for any field index
            Some(FocusTarget::CanvasField(_)) => {
                if app_state.is_canvas_edit_mode() {
                    stack.push("edit".to_string());
                } else {
                    stack.push("read_only".to_string());
                }
            }
            Some(FocusTarget::Sidebar) => stack.push("sidebar".to_string()),
            Some(FocusTarget::Button(_)) => stack.push("general".to_string()),
            _ => stack.push("general".to_string()),
        }

        stack.push("common".to_string());
        stack.push("general".to_string());
        stack.push("global".to_string());

        stack
    }

    pub fn determine_intent(
        &mut self,
        event: KeyEvent,
        state: &AppState,
        pipeline: &mut InputPipeline,
        dispatcher: &ActionDispatcher,
        router: &Router,
        config: &crate::config::binds::config::Config,
        command_mode_active: bool,
    ) -> ActionResolution {
        let context = self.assemble(state, command_mode_active, router);
        let response = pipeline.process(event, context.mode_stack.clone(), config);

        // FIX: Define a variable to hold the fallback so it lives long enough
        let fallback = FocusTarget::Button("none".into());
        let focus_identity = self.focus_manager.current()
            .unwrap_or(fallback);

        dispatcher.resolve_intent(
            response,
            &focus_identity,
            &context.focus,
        )
    }
}

impl InputOrchestrator {
    // TODO: [REPLACEMENT] Remove this entire function once Page Loaders call 
    // focus_manager.register_page() directly during initialization.
    /// This is the Stage 1 Bridge. It looks at the old flags and
    /// populates the FocusManager so the rest of the engine can use it.
    pub fn sync_with_page(&mut self, state: &mut AppState, router: &Router) {
        use crate::focus_manager::{FocusManager, FocusTarget};

        let new_targets = match &router.current {
            // Form page will eventually push its own quota, 
            // for now, we just give it one field to satisfy the logic.
            Page::Form(path) => {
                if let Some(fs) = state.form_state_for_path(path) {
                    fs.focus_targets()
                } else {
                    vec![]
                }
            }
            Page::Login(s) => {
                if s.focus_outside_canvas {
                    vec![
                        FocusTarget::Button("login".into()),
                        FocusTarget::Button("return".into()),
                    ]
                } else {
                    vec![FocusTarget::CanvasField(0), FocusTarget::CanvasField(1)]
                }
            }
            Page::Register(s) => {
                if s.focus_outside_canvas {
                    vec![
                        FocusTarget::Button("register".into()),
                        FocusTarget::Button("return".into()),
                    ]
                } else {
                    vec![FocusTarget::CanvasField(0)]
                }
            }
            // ... apply similar changes to AddTable and AddLogic ...
            _ => vec![],
        };

        if !new_targets.is_empty() && self.focus_manager.targets() != new_targets {
            self.focus_manager.targets() != new_targets.as_slice();
        }
    }
}
