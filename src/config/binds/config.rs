// src/config/binds/config.rs

use crate::interaction::input_registry::{self, InputRegistry};
use anyhow::{Context, Result};
use tui_pages::canvas::CanvasKeyBindings;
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
    #[serde(rename = "emacs")]
    Emacs,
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

#[derive(Debug, Deserialize, Default)]
pub struct ColorsConfig {
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_theme() -> String {
    "light".to_string()
}

#[derive(Debug, Deserialize, Default, Clone)]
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

#[derive(Debug, Deserialize)]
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

#[derive(Debug, Deserialize, Default)]
pub struct ModeKeybindings {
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
    #[serde(flatten)]
    pub global: HashMap<String, Vec<String>>,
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

    // Normalize bindings for canvas consumption:
    // - "shift+<char>" -> also add "<CHAR>"
    // - "shift+tab" -> also add "backtab"
    // This keeps your config human-friendly while making the canvas happy.
    fn normalize_for_canvas(map: &HashMap<String, Vec<String>>) -> HashMap<String, Vec<String>> {
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        for (action, bindings) in map {
            let mut new_list: Vec<String> = Vec::new();
            for b in bindings {
                new_list.push(b.clone());
                let blc = b.to_lowercase();
                if blc.starts_with("shift+") {
                    let parts: Vec<&str> = b.split('+').collect();
                    if parts.len() == 2 && parts[1].chars().count() == 1 {
                        let ch = parts[1].chars().next().unwrap();
                        new_list.push(ch.to_ascii_uppercase().to_string());
                    }
                    if blc == "shift+tab" {
                        new_list.push("backtab".to_string());
                    }
                }
                if blc == "shift+tab" {
                    new_list.push("backtab".to_string());
                }
            }
            out.insert(action.clone(), new_list);
        }
        out
    }

    pub fn build_canvas_keybindings(&self) -> CanvasKeyBindings {
        let nor = Self::normalize_for_canvas(&self.keybindings.nor);
        let ins = Self::normalize_for_canvas(&self.keybindings.ins);
        let sel = Self::normalize_for_canvas(&self.keybindings.sel);
        CanvasKeyBindings::from_mode_maps(&nor, &ins, &sel)
    }

    /// Builds a runtime InputRegistry from this Config.
    // input dsl
    pub fn build_input_registry(&self) -> InputRegistry {
        input_registry::load_from_config(self)
    }
}
