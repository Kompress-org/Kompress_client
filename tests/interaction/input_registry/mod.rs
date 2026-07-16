// tests/interaction/input_registry/mod.rs

use client::config::binds::config::Config;
use client::interaction::action::ResolvedAction;
use client::interaction::actions;
use tui_pages::{BindingStore, InputPipeline, InputRegistry, KeybindingConfig};

pub fn empty() -> InputRegistry<ResolvedAction> {
    InputRegistry::empty()
}

pub fn system_defaults() -> InputRegistry<ResolvedAction> {
    actions::builtin_defaults()
}

pub fn load_from_config(config: &Config) -> InputRegistry<ResolvedAction> {
    let keybinding_toml = config
        .library_keybinding_toml()
        .expect("client keybinding configuration should serialize");
    let keybinding_config = KeybindingConfig::from_toml(&keybinding_toml)
        .expect("client keybinding configuration should parse");
    let (_store, registry, _report) = BindingStore::with_user_config(
        &actions::builtin_defaults(),
        &keybinding_config,
        &actions::action_registry(),
    )
    .expect("client keybinding configuration should build");
    registry
}

pub fn build_pipeline(config: &Config, timeout_ms: u64) -> InputPipeline<ResolvedAction> {
    InputPipeline::new(load_from_config(config), timeout_ms)
}

mod input_registry_tests;
pub mod registry_contract;
