// src/executor/handler.rs
use crate::executor::action::AppAction;
use anyhow::Result;

pub trait ActionHandler {
    fn handle_action(&mut self, action: &str) -> Result<Vec<AppAction>>;
}
