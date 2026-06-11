// src/config/binds/config.rs

use crate::interaction::input_registry::{self, InputRegistry};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize}; // Added Serialize for EditorKeybindingMode if needed elsewhere
use std::collections::HashMap;
use std::path::Path;

// NEW: Editor Keybinding Mode Enum
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum EditorKeybindingMode {
    #[serde(rename = "default")]
    #[default]
    Default,
    #[serde(rename = "vim")]
    Vim,
    #[serde(rename = "helix")]
    Helix,
    #[serde(rename = "emacs")]
    Emacs,
    #[serde(rename = "vscode")]
    Vscode,
}

impl EditorKeybindingMode {
    pub fn canvas_preset(&self) -> tui_pages::canvas::BuiltinCanvasKeybindingPreset {
        match self {
            EditorKeybindingMode::Default | EditorKeybindingMode::Vim => {
                tui_pages::canvas::BuiltinCanvasKeybindingPreset::Vim
            }
            EditorKeybindingMode::Helix => tui_pages::canvas::BuiltinCanvasKeybindingPreset::Helix,
            EditorKeybindingMode::Emacs => tui_pages::canvas::BuiltinCanvasKeybindingPreset::Emacs,
            EditorKeybindingMode::Vscode => tui_pages::canvas::BuiltinCanvasKeybindingPreset::Vscode,
        }
    }
}

// NEW: Editor Configuration Struct
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorConfig {
    #[serde(default)]
    pub keybinding_mode: EditorKeybindingMode,
    #[serde(default = "default_show_line_numbers")]
    pub show_line_numbers: bool,
    #[serde(default = "default_tab_width")]
    pub tab_width: u8,
}

fn default_show_line_numbers() -> bool {
    true
}

fn default_tab_width() -> u8 {
    4
}

impl Default for EditorConfig {
    fn default() -> Self {
        EditorConfig {
            keybinding_mode: EditorKeybindingMode::default(),
            show_line_numbers: default_show_line_numbers(),
            tab_width: default_tab_width(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct ColorsConfig {
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_theme() -> String {
    "light".to_string()
}

#[derive(Debug, Deserialize, Serialize, Default, Clone)]
pub struct CommandAliases {
    #[serde(default)]
    pub save: Vec<String>,
    #[serde(default)]
    pub quit: Vec<String>,
    #[serde(default)]
    pub force_quit: Vec<String>,
    #[serde(default)]
    pub save_and_quit: Vec<String>,
    #[serde(default)]
    pub revert: Vec<String>,
    #[serde(default)]
    pub find_file_palette_toggle: Vec<String>,
    #[serde(default)]
    pub next_buffer: Vec<String>,
    #[serde(default)]
    pub previous_buffer: Vec<String>,
    #[serde(default)]
    pub close_buffer: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    #[serde(rename = "keybindings")]
    pub keybindings: ModeKeybindings,
    #[serde(default)]
    pub colors: ColorsConfig,
    #[serde(default)]
    pub editor: EditorConfig,
    #[serde(default)]
    pub commands: CommandAliases,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct ModeKeybindings {
    // `global` is flattened into the `[keybindings]` table, so its entries are
    // bare arrays. TOML requires values before sub-tables, so it must serialize
    // first — keep it as the first field.
    #[serde(flatten)]
    pub global: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub general: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub nor: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub ins: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub sel: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub command: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub picker: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub common: HashMap<String, Vec<String>>,
}

impl Config {
    /// Loads the configuration from "config.toml" in the client crate directory.
    pub fn load() -> Result<Self> {
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let config_path = Path::new(manifest_dir).join("config.toml");
        let config_str = std::fs::read_to_string(&config_path)
            .with_context(|| format!("Failed to read config file at {:?}", config_path))?;
        let config: Config = toml::from_str(&config_str)
            .with_context(|| format!("Failed to parse config file: {}. Check for syntax errors or missing fields like an empty [editor] section if you added it.", config_str))?; // Enhanced error message
        Ok(config)
    }

    /// Builds a runtime InputRegistry from this Config.
    // input dsl
    pub fn build_input_registry(&self) -> InputRegistry {
        input_registry::load_from_config(self)
    }

    /// Serialize this config to TOML. Note: a full rewrite normalizes
    /// formatting and does not preserve comments from the original file.
    pub fn to_toml_string(&self) -> Result<String> {
        toml::to_string_pretty(self).context("Failed to serialize config to TOML")
    }

    /// Persist this config back to "config.toml" in the client crate directory.
    /// Used after a runtime keybinding remap so it survives a restart.
    pub fn save(&self) -> Result<()> {
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let config_path = Path::new(manifest_dir).join("config.toml");
        std::fs::write(&config_path, self.to_toml_string()?)
            .with_context(|| format!("Failed to write config file at {:?}", config_path))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_through_toml() {
        let source = r#"
[keybindings]
force_quit = ["ctrl+c"]

[keybindings.general]
nav_up = ["up"]

[keybindings.nor]
undo = ["u"]

[keybindings.ins]
suggestion_down = ["ctrl+n"]

[editor]
keybinding_mode = "vim"
"#;
        let config: Config = toml::from_str(source).unwrap();
        let rendered = config.to_toml_string().unwrap();
        // Re-parsing the rendered output must yield the same bindings.
        let reparsed: Config = toml::from_str(&rendered).unwrap();
        assert_eq!(reparsed.keybindings.global.get("force_quit"), Some(&vec!["ctrl+c".to_string()]));
        assert_eq!(reparsed.keybindings.general.get("nav_up"), Some(&vec!["up".to_string()]));
        assert_eq!(reparsed.keybindings.nor.get("undo"), Some(&vec!["u".to_string()]));
        assert_eq!(reparsed.keybindings.ins.get("suggestion_down"), Some(&vec!["ctrl+n".to_string()]));
        assert_eq!(reparsed.editor.keybinding_mode, EditorKeybindingMode::Vim);
    }
}
