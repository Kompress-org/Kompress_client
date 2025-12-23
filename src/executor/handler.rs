// src/executor/handler.rs
use crate::action_engine::orchestrator::context::ActionContext;
use anyhow::Result;

pub trait ActionHandler {
    fn handle_action(
        &mut self,
        action: &str,
        ctx: &mut ActionContext,
    ) -> Result<String>;
}
