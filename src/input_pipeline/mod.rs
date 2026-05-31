// src/input_pipeline/mod.rs

pub mod registry;

use crate::action_engine::canvas_action::ResolvedAction;
use crate::config::binds::config::Config;

pub use tui_pages::KeyChord;

pub type InputHint = tui_pages::InputHint<ResolvedAction>;
pub type InputPipeline = tui_pages::InputPipeline<ResolvedAction>;
pub type PipelineResponse = tui_pages::PipelineResponse<ResolvedAction>;

pub fn build_pipeline(config: &Config, timeout_ms: u64) -> InputPipeline {
    tui_pages::InputPipeline::new(registry::load_from_config(config), timeout_ms)
}
