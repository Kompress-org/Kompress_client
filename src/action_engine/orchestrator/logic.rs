// src/orchestrator/logic.rs
use crate::action_engine::action_decider::handler::PageIdentifier;
use crate::executor::logic::ActionExecutor;
use crate::action_engine::orchestrator::context::CurrentContext;
use crate::pages::{Page, Router};
use crate::input_pipeline::pipeline::InputPipeline;
use crate::action_engine::action_decider::dispatcher::ActionDispatcher;
use crate::state::app::state::AppState;
use crossterm::event::KeyEvent;

pub struct InputOrchestrator;

impl InputOrchestrator {
    pub fn assemble(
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
        let mode_stack = Self::resolve_mode_stack(app_state, command_mode_active);

        CurrentContext { focus, mode_stack }
    }

    fn resolve_mode_stack(app_state: &AppState, cmd_active: bool) -> Vec<String> {
        let mut stack = Vec::new();

        // Primary Mode selection
        match (cmd_active, app_state.is_canvas_edit_mode()) {
            (true, _) => stack.push("command".to_string()),
            (_, true) => stack.push("edit".to_string()),
            _ => stack.push("read_only".to_string()),
        }

        // Add standard fallbacks
        stack.push("common".to_string());
        stack.push("global".to_string());

        stack
    }

    pub fn dispatch(
        event: KeyEvent,
        state: &mut AppState,
        pipeline: &mut InputPipeline,
        dispatcher: &ActionDispatcher,
        router: &Router,
        config: &crate::config::binds::config::Config,
        command_mode_active: bool,
    ) {
        // 1. Gather Context
        let context = Self::assemble(state, command_mode_active, router);

        // 2. Process Input via Pipeline
        let response =
            pipeline.process(event, context.mode_stack.clone(), config);

        // 3. Resolve Intent
        let resolution = dispatcher.resolve_intent(
            response,
            &context.mode_stack,
            &context.focus,
        );

        // 4. Execute (Mutate State)
        ActionExecutor::execute(resolution, state);
    }
}
