// tests/interaction/input_registry/mod.rs

use client::config::binds::config::Config;
use client::interaction::action::ResolvedAction;
use client::interaction::actions;
use tui_pages::{BindingStore, InputPipeline, InputRegistry};

pub fn empty() -> InputRegistry<ResolvedAction> {
    InputRegistry::empty()
}

pub fn system_defaults() -> InputRegistry<ResolvedAction> {
    actions::builtin_defaults(tui_pages::BuiltinNavigationPreset::Vim)
        .expect("built-in navigation preset should load")
}

pub fn load_from_config(config: &Config) -> InputRegistry<ResolvedAction> {
    let keybinding_config = config
        .keybinding_config()
        .expect("client keybinding configuration should build");
    let (_store, registry, _report) = BindingStore::with_user_config(
        &actions::builtin_defaults(config.editor.keybinding_mode.navigation_preset())
            .expect("built-in navigation preset should load"),
        &keybinding_config,
        &actions::action_registry(),
    )
    .expect("client keybinding configuration should build");
    registry
}

pub fn build_pipeline(config: &Config) -> InputPipeline<ResolvedAction> {
    InputPipeline::new(load_from_config(config))
}

mod input_registry_tests;
pub mod registry_contract;
