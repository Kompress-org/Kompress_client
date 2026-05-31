// src/command_registry/mod.rs

use crate::action_engine::canvas_action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
};
use crate::config::binds::config::Config;
use tracing::info;

pub type CommandRegistry = tui_pages::CommandRegistry<ResolvedAction>;

pub fn build_resolver(config: &Config, timeout_ms: u64) -> tui_pages::CommandResolver<ResolvedAction> {
    tui_pages::CommandResolver::new(load_from_config(config), timeout_ms)
}

pub fn load_from_config(config: &Config) -> CommandRegistry {
    let mut registry = system_defaults();
    let commands = &config.commands;

    macro_rules! register_aliases {
        ($action_name:literal, $aliases:expr, $action:expr) => {
            registry.bind_aliases($action_name, $aliases.iter().cloned(), $action.clone());
            registry.bind($action_name, $action_name, $action.clone());
        };
    }

    register_aliases!(
        "save",
        &commands.save,
        ResolvedAction::Keybind(KeybindAction::Save)
    );
    register_aliases!(
        "quit",
        &commands.quit,
        ResolvedAction::Keybind(KeybindAction::ForceQuit)
    );
    register_aliases!(
        "force_quit",
        &commands.force_quit,
        ResolvedAction::Keybind(KeybindAction::ForceQuit)
    );
    register_aliases!(
        "save_and_quit",
        &commands.save_and_quit,
        ResolvedAction::Keybind(KeybindAction::SaveAndQuit)
    );
    register_aliases!(
        "revert",
        &commands.revert,
        ResolvedAction::Keybind(KeybindAction::Revert)
    );
    register_aliases!(
        "find_file_palette_toggle",
        &commands.find_file_palette_toggle,
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::FindFilePaletteToggle
        ))
    );

    info!("CommandRegistry loaded: {} bindings", registry.len());
    registry
}

pub fn system_defaults() -> CommandRegistry {
    let mut registry = CommandRegistry::new();

    let defaults: Vec<(&str, &str, ResolvedAction)> = vec![
        ("save", "w", ResolvedAction::Keybind(KeybindAction::Save)),
        (
            "save",
            "write",
            ResolvedAction::Keybind(KeybindAction::Save),
        ),
        (
            "quit",
            "q",
            ResolvedAction::Keybind(KeybindAction::ForceQuit),
        ),
        (
            "force_quit",
            "q!",
            ResolvedAction::Keybind(KeybindAction::ForceQuit),
        ),
        (
            "save_and_quit",
            "wq",
            ResolvedAction::Keybind(KeybindAction::SaveAndQuit),
        ),
        (
            "save_and_quit",
            "x",
            ResolvedAction::Keybind(KeybindAction::SaveAndQuit),
        ),
        (
            "revert",
            "e!",
            ResolvedAction::Keybind(KeybindAction::Revert),
        ),
        (
            "find_file_palette_toggle",
            "ff",
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::FindFilePaletteToggle,
            )),
        ),
        (
            "next_buffer",
            "bn",
            ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::NextBuffer)),
        ),
        (
            "previous_buffer",
            "bp",
            ResolvedAction::Keybind(KeybindAction::Buffer(
                KeybindActionBuffer::PreviousBuffer,
            )),
        ),
        (
            "close_buffer",
            "bd",
            ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)),
        ),
    ];

    for (action_name, alias, action) in defaults {
        registry.bind(action_name, alias, action);
    }

    registry
}
