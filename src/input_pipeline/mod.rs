// src/input_pipeline/mod.rs

pub mod pipeline;
pub mod registry;

use crate::action_engine::canvas_action::ResolvedAction;

pub use tui_pages::KeyChord;

pub type InputHint = tui_pages::InputHint<ResolvedAction>;
pub type PipelineResponse = tui_pages::PipelineResponse<ResolvedAction>;
