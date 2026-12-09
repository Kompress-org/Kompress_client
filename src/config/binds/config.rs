// src/config/binds/config.rs

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
#[cfg(test)]
use toml::Value;

/// Editor paradigm. A single, editor-wide setting (`[editor] keybinding_mode`)
/// that drives both the navigation keymap and the modal text-editing engine —
/// the user never has to know that internally one half is "pages" and the other
/// is "canvas". The structured tui-pages configuration is built by
/// [`Config::keybinding_config`].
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
    /// The name this mode has in `[editor] keybinding_mode`.
    pub fn as_str(&self) -> &'static str {
        match self {
            EditorKeybindingMode::Default => "default",
            EditorKeybindingMode::Vim => "vim",
            EditorKeybindingMode::Helix => "helix",
            EditorKeybindingMode::Emacs => "emacs",
            EditorKeybindingMode::Vscode => "vscode",
        }
    }

    pub fn canvas_preset(&self) -> tui_pages::canvas::BuiltinCanvasKeybindingPreset {
        match self {
            EditorKeybindingMode::Default | EditorKeybindingMode::Vim => {
                tui_pages::canvas::BuiltinCanvasKeybindingPreset::Vim
            }
            EditorKeybindingMode::Helix => tui_pages::canvas::BuiltinCanvasKeybindingPreset::Helix,
            EditorKeybindingMode::Emacs => tui_pages::canvas::BuiltinCanvasKeybindingPreset::Emacs,
            EditorKeybindingMode::Vscode => {
                tui_pages::canvas::BuiltinCanvasKeybindingPreset::Vscode
            }
        }
    }

    pub fn navigation_preset(&self) -> tui_pages::BuiltinNavigationPreset {
        match self {
            EditorKeybindingMode::Default | EditorKeybindingMode::Vim => {
                tui_pages::BuiltinNavigationPreset::Vim
            }
            EditorKeybindingMode::Helix => tui_pages::BuiltinNavigationPreset::Helix,
            EditorKeybindingMode::Emacs => tui_pages::BuiltinNavigationPreset::Emacs,
            EditorKeybindingMode::Vscode => tui_pages::BuiltinNavigationPreset::Vscode,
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

/// UI language. Drives which Fluent catalogue (`locales/<lang>/main.ftl`) the
/// `tr!` macro resolves against. English is the source locale and fallback, so
/// any string missing from `sk`/`cs` still renders its English text.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Language {
    #[serde(rename = "en")]
    #[default]
    English,
    #[serde(rename = "sk")]
    Slovak,
    #[serde(rename = "cs")]
    Czech,
}

impl Language {
    /// The BCP-47 / Unic language identifier string this variant maps to.
    pub fn langid_str(&self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Slovak => "sk",
            Language::Czech => "cs",
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct I18nConfig {
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub date_order: DateOrder,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum DateOrder {
    #[serde(rename = "year-month-day")]
    #[default]
    YearMonthDay,
    #[serde(rename = "day-month-year")]
    DayMonthYear,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct ColorsConfig {
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_theme() -> String {
    "light".to_string()
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PickerConfig {
    #[serde(default = "default_picker_order_by")]
    pub default_order_by: String,
}

fn default_picker_order_by() -> String {
    "position desc".to_string()
}

impl Default for PickerConfig {
    fn default() -> Self {
        Self {
            default_order_by: default_picker_order_by(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct KeyMenuConfig {
    #[serde(default = "default_show_keybindings")]
    pub show_keybindings: bool,
}

fn default_show_keybindings() -> bool {
    true
}

impl Default for KeyMenuConfig {
    fn default() -> Self {
        Self {
            show_keybindings: default_show_keybindings(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct LedgerConfig {
    #[serde(default = "default_automatic_preview")]
    pub automatic_preview: bool,
}

fn default_automatic_preview() -> bool {
    true
}

impl Default for LedgerConfig {
    fn default() -> Self {
        Self {
            automatic_preview: default_automatic_preview(),
        }
    }
}

impl PickerConfig {
    fn validate(&self) -> Result<()> {
        let terms = self.default_order_by.split_whitespace().collect::<Vec<_>>();
        if terms.len() != 2 {
            anyhow::bail!("picker.default_order_by must contain exactly a column and direction");
        }
        if !matches!(terms[1].to_ascii_lowercase().as_str(), "asc" | "desc") {
            anyhow::bail!("picker.default_order_by direction must be asc or desc");
        }
        if terms[0].starts_with('%') {
            anyhow::bail!("picker.default_order_by must not include the %order_by command");
        }
        Ok(())
    }

    pub fn is_builtin_position_order(&self) -> bool {
        let terms = self.default_order_by.split_whitespace().collect::<Vec<_>>();
        terms.len() == 2
            && terms[0].eq_ignore_ascii_case("position")
            && terms[1].eq_ignore_ascii_case("desc")
    }
}

#[derive(Debug, Deserialize, Serialize, Default, Clone)]
pub struct CommandAliases {
    #[serde(default)]
    pub save: Vec<String>,
    #[serde(default)]
    pub save_and_next_entry: Vec<String>,
    #[serde(default)]
    pub quit: Vec<String>,
    #[serde(default)]
    pub force_quit: Vec<String>,
    #[serde(default)]
    pub save_and_quit: Vec<String>,
    #[serde(default)]
    pub revert: Vec<String>,
    #[serde(default)]
    pub revert_and_previous_entry: Vec<String>,
    #[serde(default)]
    pub delete_entry: Vec<String>,
    #[serde(default)]
    pub save_version: Vec<String>,
    #[serde(default)]
    pub find_file_palette_toggle: Vec<String>,
    #[serde(default)]
    pub print: Vec<String>,
    #[serde(default)]
    pub next_buffer: Vec<String>,
    #[serde(default)]
    pub previous_buffer: Vec<String>,
    #[serde(default)]
    pub close_buffer: Vec<String>,
}

/// The user-facing keybindings, one section per mode, exactly as written in
/// `config.toml`. The user binds action names to keys here without caring which
/// engine ultimately owns each action; [`Config::keybinding_config`] does
/// that split when feeding tui-pages.
pub use kompress_app::keybindings::AppKeybindings;

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct Config {
    #[serde(rename = "keybindings", default)]
    pub keybindings: AppKeybindings,
    #[serde(default)]
    pub colors: ColorsConfig,
    #[serde(default)]
    pub i18n: I18nConfig,
    #[serde(default)]
    pub editor: EditorConfig,
    #[serde(default)]
    pub picker: PickerConfig,
    #[serde(default)]
    pub key_menu: KeyMenuConfig,
    #[serde(default)]
    pub ledger: LedgerConfig,
    #[serde(default)]
    pub commands: CommandAliases,
    #[serde(default)]
    pub date_words: kompress_app::date_words::DateWords,
    #[serde(default)]
    pub storage: StorageConfig,
    #[serde(default)]
    pub ui_guide: ui_guide::snapshot::UiGuideConfig,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct StorageConfig {
    #[serde(default)]
    pub output_dir: Option<PathBuf>,
}

impl Config {
    pub fn config_path() -> Result<PathBuf> {
        Ok(crate::config::storage::ClientPaths::discover()?.config_file())
    }

    pub fn load() -> Result<Self> {
        let paths = crate::config::storage::ClientPaths::discover()?;
        paths.bootstrap_config()?;
        Self::load_from_path(&paths.config_file())
    }

    pub fn load_from_path(path: &Path) -> Result<Self> {
        let config_str = std::fs::read_to_string(&path)
            .with_context(|| format!("Failed to read config file at {:?}", path))?;
        let config: Config = toml::from_str(&config_str)
            .with_context(|| format!("Failed to parse config file: {}", config_str))?;
        config
            .picker
            .validate()
            .context("Invalid picker configuration")?;
        Ok(config)
    }

    /// Build the structured keybinding configuration consumed by tui-pages.
    /// kompress-app performs the application-to-generic keymap translation, while
    /// this TUI client supplies its canvas preset.
    ///
    /// tui-pages does the canvas-vs-keymap split itself: any binding in a modal
    /// section that names a canvas action is auto-routed to the modal editor (see
    /// `KeybindingConfig::from_keymap_with_canvas_preset`). So the user — and
    /// this client — never have to know which engine owns a given action.
    ///
    /// The result is fed directly to `TuiPages::builder().keybindings_config(..)`.
    pub fn keybinding_config(&self) -> Result<tui_pages::KeybindingConfig> {
        let parsed = self.keybindings.to_document();
        if !parsed.issues.is_empty() {
            anyhow::bail!(
                "invalid application keybindings: {}",
                parsed
                    .issues
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }
        tui_pages::KeybindingConfig::from_keymap_with_canvas_preset(
            parsed.document,
            self.editor.keybinding_mode.canvas_preset(),
        )
        .map_err(anyhow::Error::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_from(source: &str) -> Config {
        toml::from_str(source).unwrap()
    }

    #[test]
    fn builds_structured_tui_pages_config() {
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
        let parsed = config.keybinding_config().unwrap();
        let keymap_toml = parsed.keymap.to_toml().unwrap();
        let value: Value = toml::from_str(&keymap_toml).unwrap();

        // Global bare keys land under [keymap.global].
        assert_eq!(
            value["keymap"]["global"]["force_quit"],
            Value::Array(vec![Value::String("ctrl+q".into())])
        );
        assert_eq!(
            value["keymap"]["general"]["nav_up"],
            Value::Array(vec![Value::String("up".into())])
        );
        assert_eq!(
            value["keymap"]["nor"]["previous_entry"],
            Value::Array(vec![Value::String("q".into())])
        );
        assert!(value["keymap"]["nor"].get("undo").is_none());
        assert_eq!(parsed.canvas_preset.to_string(), "helix");
        assert!(parsed.canvas_overrides_toml.contains("undo"));
    }

    #[test]
    fn structured_config_builds_canvas_profile() {
        let config = config_from(
            r#"
[keybindings.general]
nav_up = ["up"]

[editor]
keybinding_mode = "vim"
"#,
        );
        let parsed = config.keybinding_config().unwrap();
        assert!(parsed.canvas_profile().is_ok());
    }

    #[test]
    fn frontend_specific_keybinding_modes_are_preserved() {
        let config = config_from(
            r#"
[keybindings.custom_mode]
custom_action = ["ctrl+x"]
"#,
        );
        let parsed = config.keybinding_config().unwrap();
        let keymap_toml = parsed.keymap.to_toml().unwrap();
        let value: Value = toml::from_str(&keymap_toml).unwrap();

        assert_eq!(
            value["keymap"]["custom_mode"]["custom_action"],
            Value::Array(vec![Value::String("ctrl+x".into())])
        );
    }

    #[test]
    fn picker_order_defaults_to_position_descending() {
        let config = config_from("");

        assert_eq!(config.picker.default_order_by, "position desc");
        assert!(config.picker.is_builtin_position_order());
        assert!(config.picker.validate().is_ok());
    }

    #[test]
    fn keybinding_menu_visibility_is_configurable() {
        let default_config = config_from("");
        assert!(default_config.key_menu.show_keybindings);

        let hidden = config_from(
            r#"
[key_menu]
show_keybindings = false
"#,
        );
        assert!(!hidden.key_menu.show_keybindings);
    }

    #[test]
    fn automatic_ledger_preview_is_configurable() {
        let default_config = config_from("");
        assert!(default_config.ledger.automatic_preview);

        let disabled = config_from(
            r#"
[ledger]
automatic_preview = false
"#,
        );
        assert!(!disabled.ledger.automatic_preview);
    }

    #[test]
    fn picker_order_accepts_column_and_direction() {
        let config = config_from(
            r#"
[picker]
default_order_by = "row_display_columns asc"
"#,
        );

        assert!(!config.picker.is_builtin_position_order());
        assert!(config.picker.validate().is_ok());
    }

    #[test]
    fn picker_order_rejects_invalid_direction() {
        let config = config_from(
            r#"
[picker]
default_order_by = "created_at sideways"
"#,
        );

        assert!(config.picker.validate().is_err());
    }
}
