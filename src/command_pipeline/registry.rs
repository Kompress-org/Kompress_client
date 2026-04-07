// src/command_pipeline/registry.rs

use crate::action_engine::canvas_action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
};
use crate::command_pipeline::response::CommandHint;
use std::collections::HashMap;
use tracing::{debug, info};

/// Maps command strings to actions.
/// Parallel to InputRegistry but for text commands instead of keychords.
#[derive(Debug, Clone)]
pub struct CommandRegistry {
    /// alias → (action_name, ResolvedAction)
    bindings: HashMap<String, (String, ResolvedAction)>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self {
            bindings: HashMap::new(),
        }
    }

    /// Load from config's [commands] section
    pub fn load_from_config(config: &crate::config::binds::config::Config) -> Self {
        let mut registry = Self::system_defaults();

        // Merge user config
        let commands = &config.commands;

        macro_rules! register_aliases {
            ($action_name:literal, $aliases:expr, $action:expr) => {
                for alias in $aliases {
                    registry.bindings.insert(
                        alias.to_lowercase(),
                        ($action_name.to_string(), $action.clone()),
                    );
                }
                // Also register the full action name itself
                registry.bindings.insert(
                    $action_name.to_lowercase(),
                    ($action_name.to_string(), $action.clone()),
                );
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

        info!(
            "CommandRegistry loaded: {} bindings",
            registry.bindings.len()
        );
        registry
    }

    /// Built-in defaults (like InputRegistry::system_defaults)
    pub fn system_defaults() -> Self {
        let mut registry = Self::new();

        // Default vim-like commands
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
                ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::PreviousBuffer)),
            ),
            (
                "close_buffer",
                "bd",
                ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)),
            ),
        ];

        for (action_name, alias, action) in defaults {
            registry
                .bindings
                .insert(alias.to_lowercase(), (action_name.to_string(), action));
        }

        registry
    }

    /// Exact match lookup
    pub fn match_action(&self, input: &str) -> Option<ResolvedAction> {
        let input = input.trim().to_lowercase();
        self.bindings.get(&input).map(|(_, action)| action.clone())
    }

    /// Check if input is a prefix of any command
    pub fn is_prefix(&self, input: &str) -> bool {
        if input.is_empty() {
            return false;
        }
        let input = input.trim().to_lowercase();
        self.bindings
            .keys()
            .any(|k| k.starts_with(&input) && k != &input)
    }

    /// Get all commands that start with input (for hints)
    pub fn get_hints(&self, input: &str) -> Vec<CommandHint> {
        let input = input.trim().to_lowercase();
        self.bindings
            .iter()
            .filter(|(alias, _)| alias.starts_with(&input) && *alias != &input)
            .map(|(alias, (action_name, _))| CommandHint {
                alias: alias.clone(),
                action_name: action_name.clone(),
            })
            .collect()
    }

    /// Get all available commands (for help/completion)
    pub fn all_commands(&self) -> Vec<CommandHint> {
        self.bindings
            .iter()
            .map(|(alias, (action_name, _))| CommandHint {
                alias: alias.clone(),
                action_name: action_name.clone(),
            })
            .collect()
    }
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::system_defaults()
    }
}
