use crate::navigation::Page;
use crate::navigation::Router;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::tui::terminal::core::TerminalCore;
use tracing::debug;

pub fn force_quit(state: &mut AppState, terminal: &mut TerminalCore) {
    debug!("force_quit");
    let _ = terminal.cleanup();
    state.interaction.should_exit = true;
}

pub fn toggle_sidebar(state: &mut AppState) {
    state.ui.show_sidebar = !state.ui.show_sidebar;
}

pub fn save_form(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
    router: &Router,
    action_ticket: tui_pages::ActionTicket,
) -> tui_pages::ActionExecution {
    if let Page::Form(path) = &router.current {
        debug!("save_form for path: {}", path);
        return crate::pages::forms::logic::handle_side_effect(
            state,
            grpc,
            orchestrator,
            crate::executor::action::AppAction::FormSave { path: path.clone() },
            action_ticket,
        );
    }
    tui_pages::ActionExecution::Completed
}

pub fn revert_form(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
    router: &Router,
    action_ticket: tui_pages::ActionTicket,
) -> tui_pages::ActionExecution {
    if let Page::Form(path) = &router.current {
        debug!("revert_form for path: {}", path);
        return crate::pages::forms::logic::handle_side_effect(
            state,
            grpc,
            orchestrator,
            crate::executor::action::AppAction::FormRevert { path: path.clone() },
            action_ticket,
        );
    }
    tui_pages::ActionExecution::Completed
}
