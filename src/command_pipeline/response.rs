// src/command_pipeline/response.rs

use crate::action_engine::canvas_action::ResolvedAction;

#[derive(Debug, Clone)]
pub struct CommandHint {
    pub alias: String,
    pub action_name: String,
}

#[derive(Debug, Clone)]
pub enum CommandResponse {
    /// Exact match found - execute this action
    Execute(ResolvedAction),
    /// Input is a prefix of one or more commands - show hints
    Incomplete(Vec<CommandHint>),
    /// No match and not a prefix of anything
    Unknown,
    /// Empty input
    Empty,
}
