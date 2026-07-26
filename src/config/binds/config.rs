// src/config/binds/config.rs

use anyhow::{Context, Result};
use serde::de::Error as DeError;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;
use toml::{Value, map::Map};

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SequenceTimeout {
    #[default]
    Disabled,
    After(Duration),
}

impl SequenceTimeout {
    pub fn input_timeout(self) -> tui_pages::SequenceTimeout {
        match self {
            SequenceTimeout::Disabled => tui_pages::SequenceTimeout::Disabled,
            SequenceTimeout::After(duration) => tui_pages::SequenceTimeout::After(duration),
        }
    }

    pub fn canvas_timeout(self) -> tui_pages::canvas::CanvasSequenceTimeout {
        match self {
            SequenceTimeout::Disabled => {
                tui_pages::canvas::CanvasSequenceTimeout::Disabled
            }
            SequenceTimeout::After(duration) => {
                tui_pages::canvas::CanvasSequenceTimeout::After(duration)
            }
        }
    }
}

impl Serialize for SequenceTimeout {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            SequenceTimeout::Disabled => serializer.serialize_str("disabled"),
            SequenceTimeout::After(duration) => {
                let milliseconds = u64::try_from(duration.as_millis())
                    .map_err(serde::ser::Error::custom)?;
                serializer.serialize_u64(milliseconds)
            }
        }
    }
}

impl<'de> Deserialize<'de> for SequenceTimeout {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum SequenceTimeoutValue {
            Name(String),
            Milliseconds(u64),
        }

        match SequenceTimeoutValue::deserialize(deserializer)? {
            SequenceTimeoutValue::Name(name) if name == "disabled" => {
                Ok(SequenceTimeout::Disabled)
            }
            SequenceTimeoutValue::Name(name) => Err(D::Error::custom(format!(
                "unknown sequence timeout {name:?}; expected \"disabled\" or milliseconds"
            ))),
            SequenceTimeoutValue::Milliseconds(milliseconds) => Ok(SequenceTimeout::After(
                Duration::from_millis(milliseconds),
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorConfig {
    #[serde(default)]
    pub keybinding_mode: EditorKeybindingMode,
    #[serde(default)]
    pub sequence_timeout: SequenceTimeout,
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
            sequence_timeout: SequenceTimeout::default(),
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
/// engine ultimately owns each action; [`Config::library_keybinding_toml`] does
/// that split when feeding tui-pages.
#[derive(Debug, Default)]
pub struct ModeKeybindings {
    // `global` is flattened into the top-level `[keybindings]` table, so its
    // entries are bare arrays. TOML requires values before sub-tables, so it must
    // serialize first — keep it as the first field.
    pub global: HashMap<String, Vec<String>>,
    pub general: HashMap<String, Vec<String>>,
    pub nor: HashMap<String, Vec<String>>,
    pub ins: HashMap<String, Vec<String>>,
    pub sel: HashMap<String, Vec<String>>,
    pub command: HashMap<String, Vec<String>>,
    pub picker: HashMap<String, Vec<String>>,
    pub common: HashMap<String, Vec<String>>,
}

impl<'de> Deserialize<'de> for ModeKeybindings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = HashMap::<String, toml::Value>::deserialize(deserializer)?;
        let mut keybindings = ModeKeybindings::default();

        for (key, value) in raw {
            match (key.as_str(), value) {
                ("general", value) => keybindings.general = mode_table("general", value)?,
                ("nor", value) => keybindings.nor = mode_table("nor", value)?,
                ("ins", value) => keybindings.ins = mode_table("ins", value)?,
                ("sel", value) => keybindings.sel = mode_table("sel", value)?,
                ("command", value) => keybindings.command = mode_table("command", value)?,
                ("picker", value) => keybindings.picker = mode_table("picker", value)?,
                ("common", value) => keybindings.common = mode_table("common", value)?,
                (mode, value) if value.is_table() => {
                    return Err(D::Error::custom(format!(
                        "unknown keybindings mode {mode:?}"
                    )));
                }
                (action, value) => {
                    keybindings
                        .global
                        .insert(action.to_string(), key_list(action, value)?);
                }
            }
        }

        Ok(keybindings)
    }
}

impl Serialize for ModeKeybindings {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let known_modes = [
            ("general", &self.general),
            ("nor", &self.nor),
            ("ins", &self.ins),
            ("sel", &self.sel),
            ("command", &self.command),
            ("picker", &self.picker),
            ("common", &self.common),
        ];
        let mode_count = known_modes
            .iter()
            .filter(|(_, bindings)| !bindings.is_empty())
            .count();

        let mut map = serializer.serialize_map(Some(self.global.len() + mode_count))?;
        for (action, keys) in &self.global {
            map.serialize_entry(action, keys)?;
        }
        for (mode, bindings) in known_modes {
            if !bindings.is_empty() {
                map.serialize_entry(mode, bindings)?;
            }
        }
        map.end()
    }
}

fn mode_table<E>(mode: &str, value: toml::Value) -> Result<HashMap<String, Vec<String>>, E>
where
    E: DeError,
{
    value
        .try_into()
        .map_err(|err| E::custom(format!("invalid keybindings.{mode} table: {err}")))
}

fn key_list<E>(action: &str, value: toml::Value) -> Result<Vec<String>, E>
where
    E: DeError,
{
    value
        .try_into()
        .map_err(|err| E::custom(format!("invalid keybindings.{action} binding list: {err}")))
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct Config {
    #[serde(rename = "keybindings", default)]
    pub keybindings: ModeKeybindings,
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
    pub commands: CommandAliases,
    #[serde(default)]
    pub storage: StorageConfig,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct StorageConfig {
    #[serde(default)]
    pub output_dir: Option<PathBuf>,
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

        let mut root = Map::new();
        if !keymap.is_empty() {
            root.insert("keymap".to_string(), Value::Table(keymap));
        }

        let mut canvas = Map::new();
        canvas.insert(
            "preset".to_string(),
            Value::String(self.editor.keybinding_mode.canvas_preset().to_string()),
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
        assert!(
            value
                .get("canvas")
                .and_then(|c| c.get("bindings"))
                .is_none()
        );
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
    fn unknown_keybinding_modes_are_rejected() {
        let err = toml::from_str::<Config>(
            r#"
[keybindings.custom_mode]
custom_action = ["ctrl+x"]
"#,
        )
        .unwrap_err();

        assert!(err.to_string().contains("unknown keybindings mode"));
    }

    #[test]
    fn sequence_timeout_supports_disabled_and_milliseconds() {
        let disabled = config_from(
            r#"
[editor]
sequence_timeout = "disabled"
"#,
        );
        assert_eq!(disabled.editor.sequence_timeout, SequenceTimeout::Disabled);

        let delayed = config_from(
            r#"
[editor]
sequence_timeout = 400
"#,
        );
        assert_eq!(
            delayed.editor.sequence_timeout,
            SequenceTimeout::After(Duration::from_millis(400))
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
    fn picker_order_accepts_column_and_direction() {
        let config = config_from(
            r#"
[picker]
default_order_by = "row_display_column asc"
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
