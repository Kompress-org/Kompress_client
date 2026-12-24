// src/interaction/command_registry.rs

use crate::config::binds::config::Config;
use crate::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
};
use tracing::info;

pub type CommandRegistry = tui_pages::CommandRegistry<ResolvedAction>;

pub fn build_resolver(
    config: &Config,
    timeout_ms: u64,
) -> tui_pages::CommandResolver<ResolvedAction> {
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
        "save_and_next_entry",
        &commands.save_and_next_entry,
        ResolvedAction::Keybind(KeybindAction::SaveAndNextEntry)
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
        "revert_and_previous_entry",
        &commands.revert_and_previous_entry,
        ResolvedAction::Keybind(KeybindAction::RevertAndPreviousEntry)
    );
    register_aliases!(
        "delete_entry",
        &commands.delete_entry,
        ResolvedAction::Keybind(KeybindAction::DeleteEntry)
    );
    register_aliases!(
        "save_version",
        &commands.save_version,
        ResolvedAction::Keybind(KeybindAction::SaveVersion)
    );
    register_aliases!(
        "find_file_palette_toggle",
        &commands.find_file_palette_toggle,
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::FindFilePaletteToggle
        ))
    );
    register_aliases!(
        "print",
        &commands.print,
        ResolvedAction::Keybind(KeybindAction::CommandLine(KeybindActionCommand::Print))
    );

    info!("CommandRegistry loaded: {} bindings", registry.len());
    registry
}

pub fn system_defaults() -> CommandRegistry {
    let mut registry = CommandRegistry::new();

    let defaults: Vec<(&str, &str, ResolvedAction)> = vec![
        ("reset_calculated", "reset_calculated", ResolvedAction::Keybind(KeybindAction::ResetCalculated)),
        ("keep_amount", "keep_amount", ResolvedAction::Keybind(KeybindAction::KeepLedgerAmount)),
        ("keep_difference", "keep_difference", ResolvedAction::Keybind(KeybindAction::KeepLedgerDifference)),
        (
            "filter",
            "filter",
            ResolvedAction::Keybind(KeybindAction::CommandLine(KeybindActionCommand::FormFilter)),
        ),
        ("save", "w", ResolvedAction::Keybind(KeybindAction::Save)),
        (
            "save",
            "write",
            ResolvedAction::Keybind(KeybindAction::Save),
        ),
        (
            "save_and_next_entry",
            "save_and_next_entry",
            ResolvedAction::Keybind(KeybindAction::SaveAndNextEntry),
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
            "revert_and_previous_entry",
            "revert_and_previous_entry",
            ResolvedAction::Keybind(KeybindAction::RevertAndPreviousEntry),
        ),
        (
            "delete_entry",
            "delete",
            ResolvedAction::Keybind(KeybindAction::DeleteEntry),
        ),
        (
            "save_version",
            "save-version",
            ResolvedAction::Keybind(KeybindAction::SaveVersion),
        ),
        (
            "find_file_palette_toggle",
            "ff",
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::FindFilePaletteToggle,
            )),
        ),
        (
            "keybindings",
            "keybindings",
            ResolvedAction::Keybind(KeybindAction::CommandLine(KeybindActionCommand::Keybindings)),
        ),
        (
            "print",
            "print",
            ResolvedAction::Keybind(KeybindAction::CommandLine(KeybindActionCommand::Print)),
        ),
        (
            "next_buffer",
            "bn",
            ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::NextBuffer)),
        ),
        (
            "previous_buffer",
            "bp",
            ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::PreviousBuffer)),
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

#[cfg(test)]
mod tests {
    use super::system_defaults;
    use crate::interaction::action::{KeybindAction, ResolvedAction};

    #[test]
    fn save_version_alias_resolves_to_save_version() {
        let registry = system_defaults();

        assert_eq!(
            registry.match_action("save-version"),
            Some(ResolvedAction::Keybind(KeybindAction::SaveVersion))
        );
    }
}
