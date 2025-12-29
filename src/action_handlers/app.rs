// src/action_handlers/app.rs

use crate::state::app::state::AppState;
use crate::tui::terminal::core::TerminalCore;
use tracing::debug;

pub struct AppHandler;

impl AppHandler {
    pub fn force_quit(state: &mut AppState, terminal: &mut TerminalCore) {
        debug!("AppHandler::force_quit");
        let _ = terminal.cleanup();
        state.interaction.should_exit = true;
    }

    pub fn toggle_sidebar(state: &mut AppState) {
        state.ui.show_sidebar = !state.ui.show_sidebar;
    }
}
