// src/command_pipeline/mod.rs

pub mod registry;

use crate::action_engine::canvas_action::ResolvedAction;
use crate::config::binds::config::Config;

pub fn build_resolver(config: &Config, timeout_ms: u64) -> tui_pages::CommandResolver<ResolvedAction> {
    tui_pages::CommandResolver::new(registry::load_from_config(config), timeout_ms)
}
