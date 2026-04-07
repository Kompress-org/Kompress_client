// src/orchestrator/context.rs

use crate::action_engine::action_decider::handler::PageIdentifier;
use crate::buffer::BufferState;
use crate::navigation::Router;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::app::state::{InteractionState, UiState};
use crate::tui::terminal::core::TerminalCore;

pub struct CurrentContext {
    pub focus: PageIdentifier,
    pub mode_stack: Vec<String>,
}

pub struct ActionContext<'a> {
    pub state: &'a mut AppState,
    // pub ui: &'a mut UiState,
    // pub interaction: &'a mut InteractionState,
    pub router: &'a mut Router,
    pub buffer: &'a mut BufferState,
    pub terminal: &'a mut TerminalCore,
    pub grpc: &'a mut GrpcClient,
}
