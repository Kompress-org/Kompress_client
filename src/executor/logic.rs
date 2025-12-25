// src/executor/logic.rs
use crate::action_engine::action_decider::handler::{
    ActionResolution, PageIdentifier,
};
use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler;
use crate::pages::{Page, Router};
use crate::state::app::state::AppState;
use crate::services::grpc_client::GrpcClient;
use crate::services::auth::AuthClient;
use crate::tui::terminal::core::TerminalCore;

use crate::buffer::BufferState;

pub struct ActionExecutor;

impl ActionExecutor {
    pub fn execute(
        resolution: ActionResolution,
        state: &mut AppState,
        grpc: &mut GrpcClient,
        router: &mut Router,
        _buffer: &mut BufferState, // TODO
        terminal: &mut TerminalCore,
    ) {
        let mut intents = Vec::new();

        // 1. Send signal to the Brain (The Page)
        if let ActionResolution::PageLogic { page_id, action, .. } =
            &resolution
        {
            let res = match &mut router.current {
                Page::Login(s) => s.handle_action(action),
                // Page::Admin(s) => s.handle_action(action),
                // Page::Intro(s) => s.handle_action(action),
                _ => Ok(vec![]),
            };
            if let Ok(p_intents) = res {
                intents = p_intents;
            }
        }

        // 2. Perform the Global Side-Effects (The Hands)
        for intent in intents {
            match intent {
                AppAction::TriggerLogin { username, password } => {
                    crate::pages::login::logic::handle_login_side_effect(username, password, state, grpc);
                }
                AppAction::ShowDialog { title, message, buttons, purpose } => {
                    state.ui.dialog.show(&title, &message, buttons, purpose);
                }
                AppAction::HideDialog => state.ui.dialog.hide(),
                AppAction::ForceQuit => {
                    let _ = terminal.cleanup();
                    std::process::exit(0);
                }
                            // Form intents are grouped and delivered to the form logic
                intent @ (AppAction::FormSave { .. } 
                | AppAction::FormRevert { .. } 
                | AppAction::FormChangePosition { .. } 
                | AppAction::FormFetchData { .. }) => {
                    crate::pages::forms::logic::handle_side_effect(state, grpc, intent);
                }
            }
        }

        // 3. Handle System-level actions (not specific to any page)
        if let ActionResolution::GlobalLogic(action) = resolution {
            match action.as_str() {
                "toggle_sidebar" => {
                    state.ui.show_sidebar = !state.ui.show_sidebar
                }
                _ => {}
            }
        }
    }
}
