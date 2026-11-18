// src/pages/keybindings/report.rs
//! Binding rows and diagnostics for the Keys page.

use super::state::HelpAction;
use crate::config::binds::Config;
use crate::interaction::{action::ResolvedAction, actions};
use std::collections::HashMap;
use tui_pages::canvas::KeyStroke;
use tui_pages::keybindings::NavigationPresetIssue;
use tui_pages::{
    ActionRegistry, BindingCatalog, BindingConflict, BindingLayer, BindingNotice, BindingSource,
    BindingStore, KeyChord, ModeId,
};

/// Modes the user meets most often come first; the rest follow by name.
const LEADING_MODES: [&str; 5] = ["global", "general", "nor", "ins", "sel"];

/// The mode stacks from input_context and canvas_mode_stack. Normal, insert and
/// select never coexist; general joins normal only in the grid.
const MODE_STACKS: &[&[&str]] = &[
    &["general", "global"],
    &["keybindings", "general", "global"],
    &["intro", "general", "global"],
    &["palette", "command"],
    &["form_search", "carry"],
    &["nor", "common", "global"],
    &["ins", "common", "global"],
    &["sel", "common", "global"],
    &["nor", "general", "common", "global"],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Default,
    Config,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Conflict,
    Shadowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Conflict,
    Invalid,
}

impl Problem {
    pub fn fix(self) -> String {
        crate::tr!(match self {
            Self::Conflict => "keybindings-page-fix-conflict",
            Self::Invalid => "keybindings-page-fix-invalid",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub section: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub layer: BindingLayer,
    pub mode: ModeId,
    pub name: String,
    pub description: String,
    pub sequence: Vec<KeyChord>,
    pub source: Source,
    pub status: Status,
    pub location: Option<Location>,
    pub defaults: Vec<Vec<KeyChord>>,
    pub notes: Vec<String>,
    pub invalid: bool,
}

impl Row {
    pub fn keys(&self) -> String {
        format_sequence(&self.sequence)
    }

    pub fn problem(&self) -> Option<Problem> {
        if self.invalid {
            Some(Problem::Invalid)
        } else if self.status == Status::Conflict {
            Some(Problem::Conflict)
        } else {
            None
        }
    }

    pub fn changed(&self) -> bool {
        self.source == Source::Config
            && !self.defaults.is_empty()
            && !self.defaults.contains(&self.sequence)
    }

    pub fn source_text(&self) -> String {
        match (self.source, &self.location) {
            (Source::Config, Some(location)) => {
                crate::tr!("keybindings-page-line", "line" => location.line)
            }
            (Source::Config, None) => crate::tr!("keybindings-page-source-config"),
            (Source::Default, _) => crate::tr!("keybindings-page-source-default"),
        }
    }

    pub fn details(&self, report: &KeybindingsReport) -> String {
        let mut notes = self.notes.clone();
        if self.status == Status::Conflict {
            notes.extend(report.rows.iter().filter(|other| self.conflicts_with(other)).map(also_bound_note));
        }
        if self.changed() {
            let defaults: Vec<String> = self.defaults.iter().map(|keys| format_sequence(keys)).collect();
            notes.push(crate::tr!("keybindings-page-default-was", "keys" => defaults.join(", ")));
        }
        if let Some(problem) = self.problem() {
            notes.push(problem.fix());
        } else if self.changed() {
            notes.push(crate::tr!("keybindings-page-restart"));
        }
        notes.join("\n")
    }

    fn conflicts_with(&self, other: &Row) -> bool {
        !other.invalid
            && other.layer == self.layer
            && other.mode == self.mode
            && other.sequence == self.sequence
            && other.name != self.name
    }
}

fn also_bound_note(other: &Row) -> String {
    let action = other.name.clone();
    match other.source {
        Source::Default => crate::tr!("keybindings-page-also-default", "action" => action),
        Source::Config if other.location.is_none() => {
            crate::tr!("keybindings-page-also-config", "action" => action)
        }
        Source::Config => {
            crate::tr!("keybindings-page-also", "action" => action, "location" => other.source_text())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Group {
    Invalid,
    Mode(ModeId),
}

impl Group {
    pub fn title(&self) -> String {
        match self {
            Self::Invalid => crate::tr!("keybindings-page-invalid-group"),
            Self::Mode(mode) => mode.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Heading { group: Group, count: usize },
    Row(usize),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeybindingsReport {
    pub preset: &'static str,
    pub problems: usize,
    pub rows: Vec<Row>,
    pub hints: Vec<(HelpAction, String)>,
}

impl KeybindingsReport {
    pub fn build(config: &Config, source: &str, macros_source: &str) -> Self {
        let mut result = Self {
            preset: config.editor.keybinding_mode.as_str(),
            ..Self::default()
        };
        if let Err(error) = result.populate(config, source, macros_source) {
            let name = crate::tr!("keybindings-page-invalid-entry");
            result.rows.insert(0, invalid_row(name, error.to_string(), None));
        }
        result.rows.sort_by_key(|row| {
            let leading = LEADING_MODES.iter().position(|mode| *mode == row.mode.as_str());
            let order = leading.unwrap_or(LEADING_MODES.len());
            (!row.invalid, order, row.mode.to_string(), row.name.clone(), row.keys())
        });
        result.mark_shadows();
        result.mark_conflicts();
        result.problems = result.rows.iter().filter(|row| row.problem().is_some()).count();
        result
    }

    fn populate(&mut self, config: &Config, source: &str, macros_source: &str) -> anyhow::Result<()> {
        let registry = actions::action_registry();
        let macros = tui_pages::ActionMacroRegistry::from_toml(macros_source, &registry)?;
        let key_config = config.keybinding_config()?;
        let (store, effective, notices) = actions::binding_store(config, &key_config, &registry)?;
        let locations = Locations::new(source);

        let mut catalog = BindingCatalog::from_registry(&effective, BindingSource::Unknown);
        // Keep conflicting user bindings even when the runtime chooses one winner.
        for binding in &store.user_keymap.bindings {
            let known = catalog.bindings.iter().any(|other| {
                other.mode == binding.mode
                    && other.action == binding.action
                    && other.sequence == binding.sequence
            });
            if !known {
                catalog.bindings.push(binding.clone());
            }
        }

        self.add_keymap_rows(config, &registry, &store, &catalog, &locations);
        self.add_canvas_rows(config, &key_config, &locations)?;
        // tui-pages does not publicly expose its macro-extended runtime registry.
        // Validate with the same macro registry, then read those bindings from the config.
        self.add_macro_rows(config, &macros, &locations)?;
        self.add_malformed_rows(config, &locations);
        for notice in &notices.notices {
            self.apply_notice(notice, &registry, &macros, &locations);
        }
        self.add_hints(&registry, &catalog);
        Ok(())
    }

    fn add_keymap_rows(
        &mut self,
        config: &Config,
        registry: &ActionRegistry<ResolvedAction>,
        store: &BindingStore<ResolvedAction>,
        catalog: &BindingCatalog<ResolvedAction>,
        locations: &Locations,
    ) {
        for binding in &catalog.bindings {
            let from_config = store
                .user_keymap
                .bindings_for_sequence(&binding.mode, &binding.sequence)
                .iter()
                .any(|user| user.action == binding.action);
            let name = from_config
                .then(|| configured_alias(config, registry, &binding.mode, &binding.action, &binding.sequence))
                .flatten()
                .unwrap_or_else(|| action_name(registry, &binding.action));
            let description = registry
                .entries()
                .iter()
                .find(|info| info.action == binding.action)
                .map_or_else(String::new, |info| info.description.to_string());
            let defaults = store
                .builtin_keymap
                .bindings_for_action(&binding.action)
                .iter()
                .filter(|default| default.mode == binding.mode)
                .map(|default| default.sequence.clone())
                .collect();
            let location = from_config.then(|| locations.find(&binding.mode, &name, &binding.sequence)).flatten();
            self.rows.push(Row {
                layer: BindingLayer::Keymap,
                mode: ModeId::owned(&binding.mode),
                name,
                description,
                sequence: binding.sequence.clone(),
                source: source_of(from_config),
                status: Status::Ok,
                location,
                defaults,
                notes: Vec::new(),
                invalid: false,
            });
        }
    }

    fn add_canvas_rows(
        &mut self,
        config: &Config,
        key_config: &tui_pages::KeybindingConfig,
        locations: &Locations,
    ) -> anyhow::Result<()> {
        let profile = key_config.canvas_profile()?;
        for entry in profile.entries() {
            let mode = entry.mode.as_str();
            let name = entry.action.as_str();
            let sequence = key_strokes_to_chords(&entry.sequence);
            let from_config = config
                .keybindings
                .modes
                .get(mode)
                .and_then(|bindings| bindings.get(name))
                .is_some_and(|keys| keys.iter().any(|key| parses_to(key, &sequence)));
            let defaults = profile
                .defaults()
                .bindings_for(entry.mode, &entry.action)
                .iter()
                .map(|keys| key_strokes_to_chords(keys))
                .collect();
            let location = from_config.then(|| locations.find(mode, name, &sequence)).flatten();
            self.rows.push(Row {
                layer: BindingLayer::Canvas,
                mode: ModeId::owned(mode),
                name: name.to_string(),
                description: entry.action.description().to_string(),
                sequence,
                source: source_of(from_config),
                status: Status::Ok,
                location,
                defaults,
                notes: Vec::new(),
                invalid: false,
            });
        }
        Ok(())
    }

    fn add_macro_rows(
        &mut self,
        config: &Config,
        macros: &tui_pages::ActionMacroRegistry<ResolvedAction>,
        locations: &Locations,
    ) -> anyhow::Result<()> {
        for (mode, bindings) in config_sections(config) {
            for (name, keys) in bindings {
                if !macros.contains(name) {
                    continue;
                }
                for key in keys {
                    let sequence = tui_pages::try_parse_binding(key)?;
                    self.rows.retain(|row| {
                        row.mode.as_str() != mode || row.sequence != sequence || row.source != Source::Default
                    });
                    let location = locations.find(mode, name, &sequence);
                    self.rows.push(Row {
                        layer: BindingLayer::Keymap,
                        mode: ModeId::owned(mode),
                        name: name.clone(),
                        description: crate::tr!("keybindings-page-macro"),
                        sequence,
                        source: Source::Config,
                        status: Status::Ok,
                        location,
                        defaults: Vec::new(),
                        notes: Vec::new(),
                        invalid: false,
                    });
                }
            }
        }
        Ok(())
    }

    fn add_malformed_rows(&mut self, config: &Config, locations: &Locations) {
        for (mode, bindings) in config_sections(config) {
            for (name, keys) in bindings {
                for key in keys {
                    if let Err(error) = tui_pages::try_parse_binding(key) {
                        let detail = crate::tr!("keybindings-page-invalid-error", "error" => error.to_string());
                        self.rows.push(invalid_row(name.clone(), detail, locations.action(mode, name)));
                    }
                }
            }
        }
    }

    fn apply_notice(
        &mut self,
        notice: &BindingNotice<ResolvedAction>,
        registry: &ActionRegistry<ResolvedAction>,
        macros: &tui_pages::ActionMacroRegistry<ResolvedAction>,
        locations: &Locations,
    ) {
        match notice {
            BindingNotice::InvalidEntry(issue) => self.add_invalid_entry(issue, registry, macros, locations),
            BindingNotice::SameLayerConflict(conflict) | BindingNotice::CrossLayerOverlap(conflict) => {
                self.apply_conflict(conflict, registry);
            }
            BindingNotice::UserOverridesDefault { mode, sequence, default_action, user_action }
            | BindingNotice::RuntimeOverrides {
                mode,
                sequence,
                previous_action: default_action,
                runtime_action: user_action,
                ..
            } => {
                let (old, new) = (action_name(registry, default_action), action_name(registry, user_action));
                if old != new {
                    let note = crate::tr!(
                        "keybindings-page-override",
                        "mode" => mode.clone(),
                        "default" => old,
                        "user" => new
                    );
                    self.note_rows(mode, sequence, &note);
                }
            }
        }
    }

    fn add_invalid_entry(
        &mut self,
        issue: &NavigationPresetIssue,
        registry: &ActionRegistry<ResolvedAction>,
        macros: &tui_pages::ActionMacroRegistry<ResolvedAction>,
        locations: &Locations,
    ) {
        let (section, name) = match issue {
            NavigationPresetIssue::UnknownAction { section, action }
            | NavigationPresetIssue::BindingsNotStringList { section, action } => (section.as_str(), action.as_str()),
            _ => ("", ""),
        };
        if macros.contains(name) {
            return;
        }
        let mut detail = crate::tr!("keybindings-page-invalid-error", "error" => issue.to_string());
        if matches!(issue, NavigationPresetIssue::UnknownAction { .. }) {
            let names = registry
                .entries()
                .iter()
                .map(|info| info.name)
                .chain(tui_pages::canvas::ALL_CANVAS_KEY_ACTIONS.iter().map(|action| action.as_str()));
            if let Some(suggestion) = suggest(name, names) {
                detail.push('\n');
                detail.push_str(&crate::tr!("keybindings-page-suggestion", "action" => suggestion));
            }
        }
        let title = if name.is_empty() { crate::tr!("keybindings-page-invalid-entry") } else { name.to_string() };
        self.rows.push(invalid_row(title, detail, locations.action(section, name)));
    }

    fn apply_conflict(
        &mut self,
        conflict: &BindingConflict<ResolvedAction>,
        registry: &ActionRegistry<ResolvedAction>,
    ) {
        match conflict {
            BindingConflict::ActiveModeShadow { sequence, first_mode, first, shadowed_mode, shadowed } => {
                // tui-pages analyses all modes as one stack; only real stacks count.
                let Some((winner, loser)) = shadow_order(first_mode, shadowed_mode) else {
                    return;
                };
                let (winning, losing) = if winner == first_mode { (first, shadowed) } else { (shadowed, first) };
                let note = shadow_note(winner, &action_name(registry, winning), loser, &action_name(registry, losing));
                for row in &mut self.rows {
                    let in_either = row.mode.as_str() == first_mode || row.mode.as_str() == shadowed_mode;
                    if row.sequence == *sequence && in_either {
                        if row.mode.as_str() == loser {
                            row.status = Status::Shadowed;
                        }
                        push_note(row, note.clone());
                    }
                }
            }
            BindingConflict::CanvasOverlap { mode, sequence, keymap_action, canvas_action, routing } => {
                let routing = crate::tr!(match routing {
                    tui_pages::CanvasRoutingPrecedence::KeymapFirst => "keybindings-page-keymap-first",
                    tui_pages::CanvasRoutingPrecedence::CanvasFirst => "keybindings-page-canvas-first",
                    tui_pages::CanvasRoutingPrecedence::StickyOwner => "keybindings-page-sticky-first",
                });
                let note = crate::tr!(
                    "keybindings-page-overlap",
                    "mode" => mode.clone(),
                    "first" => action_name(registry, keymap_action),
                    "second" => tui_pages::canvas::canvas_action_name(canvas_action).unwrap_or_default(),
                    "routing" => routing
                );
                self.note_rows(mode, sequence, &note);
            }
            _ => {}
        }
    }

    fn note_rows(&mut self, mode: &str, sequence: &[KeyChord], note: &str) {
        for row in &mut self.rows {
            if row.mode.as_str() == mode && row.sequence == sequence {
                push_note(row, note.to_string());
            }
        }
    }

    fn add_hints(
        &mut self,
        registry: &ActionRegistry<ResolvedAction>,
        catalog: &BindingCatalog<ResolvedAction>,
    ) {
        for (help, name) in HelpAction::ALL {
            let Some(action) = registry.resolve(name) else {
                continue;
            };
            let binding = ["keybindings", "general", "global"].iter().find_map(|mode| {
                catalog.bindings.iter().find(|binding| binding.mode == *mode && binding.action == action)
            });
            if let Some(binding) = binding {
                self.hints.push((*help, format_sequence(&binding.sequence)));
            }
        }
    }

    fn mark_shadows(&mut self) {
        for first in 0..self.rows.len() {
            for second in first + 1..self.rows.len() {
                let (a, b) = (&self.rows[first], &self.rows[second]);
                let comparable = !a.invalid
                    && !b.invalid
                    && a.layer == BindingLayer::Keymap
                    && b.layer == BindingLayer::Keymap
                    && a.sequence == b.sequence
                    && a.mode != b.mode;
                if !comparable {
                    continue;
                }
                let Some((winner, loser)) = shadow_order(a.mode.as_str(), b.mode.as_str()) else {
                    continue;
                };
                let a_wins = winner == a.mode.as_str();
                let (winning, losing) = if a_wins { (&a.name, &b.name) } else { (&b.name, &a.name) };
                if winning == losing {
                    continue;
                }
                let note = shadow_note(winner, winning, loser, losing);
                let losing_row = if a_wins { second } else { first };
                self.rows[losing_row].status = Status::Shadowed;
                push_note(&mut self.rows[first], note.clone());
                push_note(&mut self.rows[second], note);
            }
        }
    }

    fn mark_conflicts(&mut self) {
        for index in 0..self.rows.len() {
            let row = &self.rows[index];
            if !row.invalid && self.rows.iter().any(|other| row.conflicts_with(other)) {
                self.rows[index].status = Status::Conflict;
            }
        }
    }
}

fn source_of(from_config: bool) -> Source {
    if from_config { Source::Config } else { Source::Default }
}

fn parses_to(key: &str, sequence: &[KeyChord]) -> bool {
    tui_pages::try_parse_binding(key).is_ok_and(|parsed| parsed == sequence)
}

/// Every keybinding section the terminal client reads, with its mode.
fn config_sections(config: &Config) -> impl Iterator<Item = (&str, &HashMap<String, Vec<String>>)> {
    let modes = config.keybindings.modes.iter();
    std::iter::once(("global", &config.keybindings.global))
        .chain(modes.filter(|(mode, _)| mode.as_str() != "tauri").map(|(mode, bindings)| (mode.as_str(), bindings)))
}

/// The name the user wrote for this binding, which may be an alias of the action.
fn configured_alias(
    config: &Config,
    registry: &ActionRegistry<ResolvedAction>,
    mode: &str,
    action: &ResolvedAction,
    sequence: &[KeyChord],
) -> Option<String> {
    let bindings = if mode == "global" { Some(&config.keybindings.global) } else { config.keybindings.modes.get(mode) };
    bindings?
        .iter()
        .find(|(alias, keys)| {
            registry.resolve(alias).as_ref() == Some(action) && keys.iter().any(|key| parses_to(key, sequence))
        })
        .map(|(alias, _)| alias.clone())
}

fn shadow_note(winner: &str, winning: &str, loser: &str, losing: &str) -> String {
    crate::tr!(
        "keybindings-page-shadow",
        "winner" => winner.to_string(),
        "first" => winning.to_string(),
        "mode" => loser.to_string(),
        "shadowed" => losing.to_string()
    )
}

fn push_note(row: &mut Row, note: String) {
    if !row.notes.contains(&note) {
        row.notes.push(note);
    }
}

fn invalid_row(name: String, description: String, location: Option<Location>) -> Row {
    Row {
        layer: BindingLayer::Keymap,
        mode: ModeId::borrowed("invalid"),
        name,
        description: description.clone(),
        sequence: Vec::new(),
        source: Source::Config,
        status: Status::Ok,
        location,
        defaults: Vec::new(),
        notes: vec![description],
        invalid: true,
    }
}

fn action_name(registry: &ActionRegistry<ResolvedAction>, action: &ResolvedAction) -> String {
    registry
        .entries()
        .iter()
        .find(|info| &info.action == action)
        .map_or_else(|| format!("{action:?}"), |info| info.name.to_string())
}

pub fn format_sequence(sequence: &[KeyChord]) -> String {
    sequence.iter().map(KeyChord::display_string).collect::<Vec<_>>().join(" ")
}

pub fn key_strokes_to_chords(sequence: &[KeyStroke]) -> Vec<KeyChord> {
    sequence.iter().map(|stroke| KeyChord::new(stroke.code.to_crossterm(), stroke.modifiers.to_crossterm())).collect()
}

/// Which of two modes wins when they are really active together: `(winner, loser)`.
pub fn shadow_order<'a>(first: &'a str, second: &'a str) -> Option<(&'a str, &'a str)> {
    MODE_STACKS.iter().find_map(|stack| {
        let first_position = stack.iter().position(|mode| *mode == first)?;
        let second_position = stack.iter().position(|mode| *mode == second)?;
        Some(if first_position < second_position { (first, second) } else { (second, first) })
    })
}

/// One place an action or one of its keys is written in the config file.
/// `sequence` is `None` for the action's own line.
struct ConfigEntry {
    section: String,
    action: String,
    sequence: Option<Vec<KeyChord>>,
    line: usize,
}

struct Locations {
    entries: Vec<ConfigEntry>,
}

impl Locations {
    fn new(source: &str) -> Self {
        let mut result = Self { entries: Vec::new() };
        let Ok(document) = source.parse::<toml_edit::Document<String>>() else {
            return result;
        };
        let Some(table) = document.get("keybindings").and_then(|item| item.as_table()) else {
            return result;
        };
        for (name, item) in table.iter() {
            if let Some(section) = item.as_table() {
                let section_name = format!("keybindings.{name}");
                for (action, value) in section.iter() {
                    result.add_action(source, &section_name, action, value);
                }
            } else {
                result.add_action(source, "keybindings", name, item);
            }
        }
        result
    }

    fn add_action(&mut self, source: &str, section: &str, action: &str, value: &toml_edit::Item) {
        if let Some(line) = line_of(source, value.span()) {
            self.push(section, action, None, line);
        }
        let Some(array) = value.as_array() else {
            return;
        };
        for key in array.iter() {
            let (Some(text), Some(line)) = (key.as_str(), line_of(source, key.span())) else {
                continue;
            };
            if let Ok(sequence) = tui_pages::try_parse_binding(text) {
                self.push(section, action, Some(sequence), line);
            }
        }
    }

    fn push(&mut self, section: &str, action: &str, sequence: Option<Vec<KeyChord>>, line: usize) {
        self.entries.push(ConfigEntry {
            section: section.to_string(),
            action: action.to_string(),
            sequence,
            line,
        });
    }

    fn action(&self, section: &str, action: &str) -> Option<Location> {
        let section = if section == "global" {
            "keybindings".to_string()
        } else {
            format!("keybindings.{}", section.trim_start_matches("keymap."))
        };
        self.entries
            .iter()
            .find(|entry| entry.section == section && entry.action == action)
            .map(ConfigEntry::location)
    }

    /// `AppKeybindings` maps bare keys to global and named sections literally, so
    /// a mode has exactly one section. `common` is its own active canvas mode, not
    /// an alias for nor, ins and sel.
    fn find(&self, mode: &str, action: &str, sequence: &[KeyChord]) -> Option<Location> {
        let section = if mode == "global" { "keybindings".to_string() } else { format!("keybindings.{mode}") };
        let in_section = |entry: &&ConfigEntry| entry.section == section && entry.action == action;
        self.entries
            .iter()
            .filter(in_section)
            .find(|entry| entry.sequence.as_deref() == Some(sequence))
            .or_else(|| self.entries.iter().filter(in_section).find(|entry| entry.sequence.is_none()))
            .map(ConfigEntry::location)
    }
}

impl ConfigEntry {
    fn location(&self) -> Location {
        Location { section: self.section.clone(), line: self.line }
    }
}

fn line_of(source: &str, span: Option<std::ops::Range<usize>>) -> Option<usize> {
    let start = span?.start;
    Some(source[..start].bytes().filter(|byte| *byte == b'\n').count() + 1)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let mut previous: Vec<usize> = (0..=b.chars().count()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut next = vec![i + 1];
        for (j, y) in b.chars().enumerate() {
            let substitution = previous[j] + usize::from(x != y);
            next.push((previous[j + 1] + 1).min(next[j] + 1).min(substitution));
        }
        previous = next;
    }
    *previous.last().unwrap_or(&0)
}

fn suggest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<String> {
    let limit = (name.chars().count() / 3 + 1).clamp(1, 3);
    candidates
        .map(|candidate| (edit_distance(name, candidate), candidate))
        .filter(|(distance, _)| *distance <= limit)
        .min()
        .map(|(_, candidate)| candidate.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(source: &str) -> KeybindingsReport {
        KeybindingsReport::build(&toml::from_str(source).unwrap(), source, "")
    }

    #[test]
    fn per_key_source_and_location() {
        let report = report("[keybindings.common]\nnav_up = ['ctrl+y']\n");
        let config = report.rows.iter().find(|row| row.name == "nav_up" && row.keys() == "Ctrl+y").unwrap();
        assert_eq!(config.source, Source::Config);
        assert_eq!(config.location.as_ref().unwrap().line, 2);
        assert!(report.rows.iter().any(|row| row.name == "nav_up" && row.source == Source::Default));
    }

    #[test]
    fn locations_across_sections_and_multiline_arrays() {
        let source = "[keybindings]\nsave=['ctrl+s']\n[keybindings.common]\nquit=['ctrl+q']\n\
                      [keybindings.nor]\nsave=[\n 'ctrl+y',\n 'ctrl+w',\n]\n";
        let locations = Locations::new(source);
        for (mode, name, key, line, section) in [
            ("global", "save", "ctrl+s", 2, "keybindings"),
            ("common", "quit", "ctrl+q", 4, "keybindings.common"),
            ("nor", "save", "ctrl+y", 7, "keybindings.nor"),
            ("nor", "save", "ctrl+w", 8, "keybindings.nor"),
        ] {
            let location = locations.find(mode, name, &tui_pages::parse_binding(key)).unwrap();
            assert_eq!(location.line, line);
            assert_eq!(location.section, section);
        }
        assert!(locations.find("ins", "save", &tui_pages::parse_binding("ctrl+y")).is_none());
        assert!(Locations::new("[broken").entries.is_empty());
    }

    #[test]
    fn unknown_action_suggests_a_registered_name() {
        let report = report("[keybindings.common]\nsvae=['ctrl+y']");
        let invalid = report.rows.iter().find(|row| row.invalid).unwrap();
        assert!(invalid.details(&report).contains("save"));
        assert_eq!(suggest("svae", ["save", "quit"].into_iter()), Some("save".into()));
        assert_eq!(suggest("completely_unknown", ["save", "quit"].into_iter()), None);
        assert!(report.problems > 0);
    }

    #[test]
    fn malformed_binding_config_becomes_an_invalid_row() {
        let report = report("[keybindings]\nsave=['notakey']");
        assert!(report.rows.iter().any(|row| row.invalid));
    }

    #[test]
    fn shadow_filter_uses_real_stack_order() {
        assert_eq!(shadow_order("nor", "ins"), None);
        assert_eq!(shadow_order("general", "ins"), None);
        assert_eq!(shadow_order("global", "nor"), Some(("nor", "global")));
        assert_eq!(shadow_order("general", "nor"), Some(("nor", "general")));
        let report = report("[keybindings.nor]\nsave=['ctrl+y']\n[keybindings.ins]\nquit=['ctrl+y']");
        assert!(report.rows.iter().filter(|row| row.keys() == "Ctrl+y").all(|row| row.status == Status::Ok));
    }

    #[test]
    fn macro_bindings_remain_visible_and_valid() {
        let source = "[keybindings]\nsaveandundo=['ctrl+y']";
        let config = toml::from_str(source).unwrap();
        let report = KeybindingsReport::build(&config, source, "[macros]\nsaveandundo=['save','undo']");
        let row = report.rows.iter().find(|row| row.name == "saveandundo").unwrap();
        assert!(!row.invalid);
        assert_eq!(row.source, Source::Config);
        assert_eq!(row.keys(), "Ctrl+y");
        assert_eq!(row.location.as_ref().unwrap().line, 2);
    }

    #[test]
    fn conflict_retains_both_actions_and_other_locations() {
        let report = report("[keybindings.common]\nsave=['ctrl+y']\nquit=['ctrl+y']");
        let rows: Vec<_> = report
            .rows
            .iter()
            .filter(|row| row.mode.as_str() == "common" && row.keys() == "Ctrl+y")
            .collect();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row.status == Status::Conflict));
        assert!(rows[0].details(&report).contains(&rows[1].name));
        assert_eq!(report.problems, 2);
    }

    #[test]
    fn a_conflict_with_a_default_key_says_by_default() {
        let mut row = report("").rows.into_iter().find(|row| !row.invalid).unwrap();
        row.source = Source::Default;
        assert!(also_bound_note(&row).contains("default"));
        row.source = Source::Config;
        row.location = None;
        assert!(also_bound_note(&row).contains("config"));
        row.location = Some(Location { section: "keybindings.nor".into(), line: 57 });
        assert!(also_bound_note(&row).contains("57"));
    }
}
