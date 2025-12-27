// src/executor/handler.rs
use crate::executor::action::AppAction;
use crate::action_engine::canvas_action::ResolvedAction;
use anyhow::Result;

/// Common interface to deliver high‑level actions to pages or components.
pub trait ActionHandler {
    fn handle_action(&mut self, action: &ResolvedAction) -> Result<Vec<AppAction>>;
}
