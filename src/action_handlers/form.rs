// src/action_handlers/form.rs

use crate::state::app::state::AppState;
use crate::services::grpc_client::GrpcClient;
use crate::navigation::Router;
use crate::navigation::Page;
use tracing::debug;

pub struct FormHandler;

impl FormHandler {
    pub fn save(state: &mut AppState, grpc: &mut GrpcClient, router: &Router) {
        if let Page::Form(path) = &router.current {
            debug!("FormHandler::save for path: {}", path);
            // Delegate to existing form logic
            crate::pages::forms::logic::handle_side_effect(
                state,
                grpc,
                crate::executor::action::AppAction::FormSave { path: path.clone() },
            );
        }
    }

    pub fn revert(state: &mut AppState, grpc: &mut GrpcClient, router: &Router) {
        if let Page::Form(path) = &router.current {
            debug!("FormHandler::revert for path: {}", path);
            crate::pages::forms::logic::handle_side_effect(
                state,
                grpc,
                crate::executor::action::AppAction::FormRevert { path: path.clone() },
            );
        }
    }
}
