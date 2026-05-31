// src/command_pipeline/mod.rs

pub mod registry;
pub mod resolver;

use crate::action_engine::canvas_action::ResolvedAction;

pub type CommandHint = tui_pages::CommandHint;
pub type CommandResponse = tui_pages::CommandResponse<ResolvedAction>;
