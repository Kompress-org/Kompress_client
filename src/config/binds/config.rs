// src/config/binds/config.rs

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use toml::{map::Map, Value};

/// Editor paradigm. A single, editor-wide setting (`[editor] keybinding_mode`)
/// that drives both the navigation keymap and the modal text-editing engine —
/// the user never has to know that internally one half is "pages" and the other
/// is "canvas". The translation to tui-pages' schema happens in
/// [`Config::library_keybinding_toml`].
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
    /// The tui-pages canvas preset name this mode maps to. `Default` follows Vim,
    /// matching tui-pages' own default preset.
    pub fn preset_name(&self) -> &'static str {
        match self {
            EditorKeybindingMode::Default | EditorKeybindingMode::Vim => "vim",
            EditorKeybindingMode::Helix => "helix",
            EditorKeybindingMode::Emacs => "emacs",
            EditorKeybindingMode::Vscode => "vscode",
        }
    }
}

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

/// The user-facing keybindings, one section per mode, exactly as written in
/// `config.toml`. The user binds action names to keys here without caring which
/// engine ultimately owns each action; [`Config::library_keybinding_toml`] does
/// that split when feeding tui-pages.
#[derive(Debug, Deserialize, Serialize, Default)]
pub struct ModeKeybindings {
    // `global` is flattened into the top-level `[keybindings]` table, so its
    // entries are bare arrays. TOML requires values before sub-tables, so it must
    // serialize first — keep it as the first field.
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
    #[serde(flatten)]
    pub extra: HashMap<String, HashMap<String, Vec<String>>>,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct Config {
    #[serde(rename = "keybindings", default)]
    pub keybindings: ModeKeybindings,
    #[serde(default)]
    pub colors: ColorsConfig,
    #[serde(default)]
    pub editor: EditorConfig,
    #[serde(default)]
    pub commands: CommandAliases,
}

fn keys_to_value(keys: &[String]) -> Value {
    Value::Array(keys.iter().cloned().map(Value::String).collect())
}

fn insert_keybinding_section(
    keymap: &mut Map<String, Value>,
    mode: &str,
    bindings: &HashMap<String, Vec<String>>,
) {
    if bindings.is_empty() {
        return;
    }

    let mut section = Map::new();
    for (action, keys) in bindings {
        section.insert(action.clone(), keys_to_value(keys));
    }
    keymap.insert(mode.to_string(), Value::Table(section));
}

impl Config {
    /// The on-disk config path (the client crate's `config.toml`).
    pub fn config_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("config.toml")
    }

    /// Loads the client configuration from `config.toml`.
    pub fn load() -> Result<Self> {
        let path = Self::config_path();
        let config_str = std::fs::read_to_string(&path)
            .with_context(|| format!("Failed to read config file at {:?}", path))?;
        let config: Config = toml::from_str(&config_str)
            .with_context(|| format!("Failed to parse config file: {}", config_str))?;
        Ok(config)
    }

    /// Translate the user-facing `[keybindings.*]` / `[editor]` config into the
    /// schema tui-pages understands (`[keymap.*]` + `[canvas] preset`). This is a
    /// straight rename — every section, including the modal `nor`/`ins`/`sel`
    /// ones, becomes a `[keymap.<mode>]` table, and `editor.keybinding_mode`
    /// becomes the `[canvas] preset`.
    ///
    /// tui-pages does the canvas-vs-keymap split itself: any binding in a modal
    /// section that names a canvas action is auto-routed to the modal editor (see
    /// `KeybindingConfig::from_toml`). So the user — and this client — never have
    /// to know which engine owns a given action.
    ///
    /// The result is fed to `TuiPages::builder().keybindings_toml(..)` and
    /// `KeybindingConfig::from_toml(..)`.
    pub fn library_keybinding_toml(&self) -> Result<String> {
        let kb = &self.keybindings;
        let mut keymap = Map::new();
        insert_keybinding_section(&mut keymap, "global", &kb.global);
        insert_keybinding_section(&mut keymap, "general", &kb.general);
        insert_keybinding_section(&mut keymap, "common", &kb.common);
        insert_keybinding_section(&mut keymap, "command", &kb.command);
        insert_keybinding_section(&mut keymap, "picker", &kb.picker);
        insert_keybinding_section(&mut keymap, "nor", &kb.nor);
        insert_keybinding_section(&mut keymap, "ins", &kb.ins);
        insert_keybinding_section(&mut keymap, "sel", &kb.sel);
        for (mode, bindings) in &kb.extra {
            insert_keybinding_section(&mut keymap, mode, bindings);
        }

        let mut root = Map::new();
        if !keymap.is_empty() {
            root.insert("keymap".to_string(), Value::Table(keymap));
        }

        let mut canvas = Map::new();
        canvas.insert(
            "preset".to_string(),
            Value::String(self.editor.keybinding_mode.preset_name().to_string()),
        );
        root.insert("canvas".to_string(), Value::Table(canvas));

        toml::to_string(&Value::Table(root))
            .context("failed to build keybinding TOML for tui-pages")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_from(source: &str) -> Config {
        toml::from_str(source).unwrap()
    }

    #[test]
    fn translates_unified_config_into_library_schema() {
        // The user writes one keybindings table + an editor mode; the client
        // renames sections to the `[keymap.*]` + `[canvas] preset` schema. The
        // canvas-vs-keymap split is tui-pages' job, so even modal bindings stay
        // under `[keymap.*]` here.
        let config = config_from(
            r#"
[keybindings]
force_quit = ["ctrl+q"]

[keybindings.general]
nav_up = ["up"]

[keybindings.nor]
previous_entry = ["q"]
undo = ["ctrl+z"]

[editor]
keybinding_mode = "helix"
"#,
        );
        let toml_out = config.library_keybinding_toml().unwrap();
        let value: Value = toml::from_str(&toml_out).unwrap();

        // Global bare keys land under [keymap.global].
        assert_eq!(
            value["keymap"]["global"]["force_quit"],
            Value::Array(vec![Value::String("ctrl+q".into())])
        );
        assert_eq!(
            value["keymap"]["general"]["nav_up"],
            Value::Array(vec![Value::String("up".into())])
        );
        // Both modal bindings stay under [keymap.nor]; tui-pages routes `undo` to
        // the canvas engine when it parses this.
        assert_eq!(
            value["keymap"]["nor"]["previous_entry"],
            Value::Array(vec![Value::String("q".into())])
        );
        assert_eq!(
            value["keymap"]["nor"]["undo"],
            Value::Array(vec![Value::String("ctrl+z".into())])
        );
        assert!(value.get("canvas").and_then(|c| c.get("bindings")).is_none());
        assert_eq!(value["canvas"]["preset"], Value::String("helix".into()));
    }

    #[test]
    fn library_toml_parses_through_tui_pages() {
        let config = config_from(
            r#"
[keybindings.general]
nav_up = ["up"]

[editor]
keybinding_mode = "vim"
"#,
        );
        let toml_out = config.library_keybinding_toml().unwrap();
        // tui-pages must accept what we emit, including the canvas preset.
        let parsed = tui_pages::KeybindingConfig::from_toml(&toml_out).unwrap();
        assert!(parsed.canvas_profile().is_ok());
    }

    #[test]
    fn unknown_keybinding_modes_are_preserved() {
        let config = config_from(
            r#"
[keybindings.custom_mode]
custom_action = ["ctrl+x"]
"#,
        );
        let toml_out = config.library_keybinding_toml().unwrap();
        let value: Value = toml::from_str(&toml_out).unwrap();

        assert_eq!(
            value["keymap"]["custom_mode"]["custom_action"],
            Value::Array(vec![Value::String("ctrl+x".into())])
        );
    }
}
