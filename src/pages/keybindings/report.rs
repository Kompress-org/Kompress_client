// src/pages/keybindings/report.rs
//! What the page shows, read from the tui-pages binding store and its report.

use crate::config::binds::Config;
use crate::interaction::action::ResolvedAction;
use crate::interaction::actions;
use std::collections::BTreeMap;
use tui_pages::canvas::KeyStroke;
use tui_pages::keybindings::NavigationPresetIssue;
use tui_pages::{ActionRegistry, BindingCatalog, BindingConflict, BindingNotice, BindingSource, KeyChord};

/// Modes the user meets most often come first; the rest follow by name.
const LEADING_MODES: [&str; 5] = ["global", "general", "nor", "ins", "sel"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Problem,
    Note,
    Default,
    Config,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub keys: String,
    pub origin: Origin,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Heading { title: String, count: usize },
    Row(Row),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeybindingsReport {
    pub preset: &'static str,
    pub problems: usize,
    pub notes: usize,
    pub bindings: usize,
    pub entries: Vec<Entry>,
}

impl KeybindingsReport {
    pub fn build(config: &Config) -> anyhow::Result<Self> {
        let keybinding_config = config.keybinding_config()?;
        let registry = actions::action_registry();
        let (store, effective, report) = actions::binding_store(config, &keybinding_config, &registry)?;

        let mut problems = Vec::new();
        let mut notes = Vec::new();
        for notice in &report.notices {
            let Some(row) = notice_row(notice, &registry) else {
                continue;
            };
            let group = match row.origin {
                Origin::Problem => &mut problems,
                _ => &mut notes,
            };
            // tui-pages checks overlaps per input context, so one can repeat.
            if !group.contains(&row) {
                group.push(row);
            }
        }

        let mut modes: BTreeMap<String, BTreeMap<String, Row>> = BTreeMap::new();
        for binding in BindingCatalog::from_registry(&effective, BindingSource::Unknown).bindings {
            let from_config = store
                .user_keymap
                .bindings_for_sequence(&binding.mode, &binding.sequence)
                .iter()
                .any(|user| user.action == binding.action);
            add_binding(
                &mut modes,
                binding.mode,
                action_name(&registry, &binding.action),
                action_description(&registry, &binding.action),
                &binding.sequence,
                from_config,
            );
        }
        for entry in keybinding_config.canvas_profile()?.entries() {
            let mode = entry.mode.as_str().to_string();
            let sequence = key_strokes_to_chords(&entry.sequence);
            let from_config = !store.user_canvas.bindings_for_sequence(&mode, &sequence).is_empty();
            add_binding(
                &mut modes,
                mode,
                entry.action.as_str().to_string(),
                entry.action.description().to_string(),
                &sequence,
                from_config,
            );
        }

        let mut result = Self {
            preset: config.editor.keybinding_mode.as_str(),
            problems: problems.len(),
            notes: notes.len(),
            ..Self::default()
        };
        result.push_group(crate::tr!("keybindings-page-problems"), problems);

        let mut modes: Vec<_> = modes.into_iter().collect();
        modes.sort_by_key(|(mode, _)| {
            let position = LEADING_MODES.iter().position(|leading| leading == mode);
            (position.unwrap_or(LEADING_MODES.len()), mode.clone())
        });
        for (mode, rows) in modes {
            let rows: Vec<Row> = rows.into_values().collect();
            result.bindings += rows.len();
            result.push_group(mode, rows);
        }
        result.push_group(crate::tr!("keybindings-page-notes"), notes);
        Ok(result)
    }

    fn push_group(&mut self, title: String, rows: Vec<Row>) {
        if rows.is_empty() {
            return;
        }
        self.entries.push(Entry::Heading { title, count: rows.len() });
        self.entries.extend(rows.into_iter().map(Entry::Row));
    }

    /// Rows the user can move over. Headings are only labels.
    pub fn row_count(&self) -> usize {
        self.entries.iter().filter(|entry| matches!(entry, Entry::Row(_))).count()
    }

    /// Where the `item`th row sits among all entries, headings included.
    pub fn entry_index(&self, item: usize) -> Option<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches!(entry, Entry::Row(_)))
            .nth(item)
            .map(|(index, _)| index)
    }
}

fn add_binding(
    modes: &mut BTreeMap<String, BTreeMap<String, Row>>,
    mode: String,
    name: String,
    detail: String,
    sequence: &[KeyChord],
    from_config: bool,
) {
    let keys = format_sequence(sequence);
    let row = modes.entry(mode).or_default().entry(name.clone()).or_insert_with(|| Row {
        name,
        keys: String::new(),
        origin: Origin::Default,
        detail,
    });
    if !row.keys.split(", ").any(|existing| existing == keys) {
        if !row.keys.is_empty() {
            row.keys.push_str(", ");
        }
        row.keys.push_str(&keys);
    }
    if from_config {
        row.origin = Origin::Config;
    }
}

/// The row a notice shows as, named after the function it is about. `None` for
/// a notice that says nothing to the reader, such as a key moving between two
/// actions that share one name.
fn notice_row(notice: &BindingNotice<ResolvedAction>, registry: &ActionRegistry<ResolvedAction>) -> Option<Row> {
    let name_of = |action: &ResolvedAction| action_name(registry, action);
    let row = |name: String, keys: String, origin, detail| Some(Row { name, keys, origin, detail });
    let override_row = |mode: &String, sequence: &[KeyChord], old: &ResolvedAction, new: &ResolvedAction| {
        let (old, new) = (name_of(old), name_of(new));
        if old == new {
            return None;
        }
        let detail = crate::tr!("keybindings-page-override", "mode" => mode.clone(), "default" => old, "user" => new.clone());
        row(new, format_sequence(sequence), Origin::Note, detail)
    };
    match notice {
        BindingNotice::InvalidEntry(issue) => row(
            match issue {
                NavigationPresetIssue::UnknownAction { section, action }
                | NavigationPresetIssue::BindingsNotStringList { section, action } => format!("{section}.{action}"),
                _ => crate::tr!("keybindings-page-invalid-entry"),
            },
            String::new(),
            Origin::Problem,
            issue.to_string(),
        ),
        BindingNotice::SameLayerConflict(BindingConflict::SameModeDuplicate { mode, sequence, first, second }) => row(
            name_of(first),
            format_sequence(sequence),
            Origin::Problem,
            crate::tr!("keybindings-page-duplicate", "mode" => mode.clone(), "first" => name_of(first), "second" => name_of(second)),
        ),
        BindingNotice::UserOverridesDefault { mode, sequence, default_action, user_action } => {
            override_row(mode, sequence, default_action, user_action)
        }
        BindingNotice::RuntimeOverrides { mode, sequence, previous_action, runtime_action, .. } => {
            override_row(mode, sequence, previous_action, runtime_action)
        }
        BindingNotice::SameLayerConflict(BindingConflict::ActiveModeShadow { sequence, first, shadowed_mode, shadowed, .. })
        | BindingNotice::CrossLayerOverlap(BindingConflict::ActiveModeShadow { sequence, first, shadowed_mode, shadowed, .. }) => row(
            name_of(first),
            format_sequence(sequence),
            Origin::Note,
            crate::tr!(
                "keybindings-page-shadow",
                "first" => name_of(first),
                "mode" => shadowed_mode.clone(),
                "shadowed" => name_of(shadowed)
            ),
        ),
        BindingNotice::CrossLayerOverlap(BindingConflict::SameModeDuplicate { mode, sequence, first, second }) => row(
            name_of(first),
            format_sequence(sequence),
            Origin::Note,
            crate::tr!("keybindings-page-duplicate", "mode" => mode.clone(), "first" => name_of(first), "second" => name_of(second)),
        ),
        BindingNotice::SameLayerConflict(BindingConflict::CanvasOverlap { mode, sequence, keymap_action, canvas_action, .. })
        | BindingNotice::CrossLayerOverlap(BindingConflict::CanvasOverlap { mode, sequence, keymap_action, canvas_action, .. }) => row(
            name_of(keymap_action),
            format_sequence(sequence),
            Origin::Note,
            crate::tr!(
                "keybindings-page-overlap",
                "mode" => mode.clone(),
                "first" => name_of(keymap_action),
                "second" => format!("{canvas_action:?}")
            ),
        ),
    }
}

fn action_name(registry: &ActionRegistry<ResolvedAction>, action: &ResolvedAction) -> String {
    registry
        .entries()
        .iter()
        .find(|info| &info.action == action)
        .map_or_else(|| format!("{action:?}"), |info| info.name.to_string())
}

fn action_description(registry: &ActionRegistry<ResolvedAction>, action: &ResolvedAction) -> String {
    registry
        .entries()
        .iter()
        .find(|info| &info.action == action)
        .map_or_else(String::new, |info| info.description.to_string())
}

fn format_sequence(sequence: &[KeyChord]) -> String {
    sequence.iter().map(KeyChord::display_string).collect::<Vec<_>>().join(" ")
}

pub fn key_strokes_to_chords(sequence: &[KeyStroke]) -> Vec<KeyChord> {
    sequence.iter().map(|stroke| KeyChord::new(stroke.code, stroke.modifiers)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(source: &str) -> KeybindingsReport {
        let config: Config = toml::from_str(source).expect("config parses");
        KeybindingsReport::build(&config).expect("report builds")
    }

    fn rows(report: &KeybindingsReport) -> impl Iterator<Item = &Row> {
        report.entries.iter().filter_map(|entry| match entry {
            Entry::Row(row) => Some(row),
            Entry::Heading { .. } => None,
        })
    }

    #[test]
    fn a_plain_config_reports_bindings_and_no_problems() {
        let report = report("");
        assert_eq!(report.problems, 0);
        assert!(report.bindings > 0);
        assert_eq!(report.preset, "default");
        assert!(rows(&report).all(|row| row.origin != Origin::Config));
    }

    #[test]
    fn a_key_from_the_config_says_so() {
        let report = report("[keybindings.common]\nsave = [\"ctrl+y\"]\n");
        let row = rows(&report).find(|row| row.name == "save" && row.keys.contains("Ctrl+y")).unwrap();
        assert_eq!(row.origin, Origin::Config);
    }

    #[test]
    fn an_unknown_action_is_a_problem() {
        let report = report("[keybindings.common]\nnot_a_function = [\"ctrl+y\"]\n");
        assert_eq!(report.problems, 1);
        let row = rows(&report).next().unwrap();
        assert_eq!(row.origin, Origin::Problem);
        assert_eq!(row.name, "common.not_a_function");
        assert!(row.detail.contains("not_a_function"));
        assert!(matches!(&report.entries[0], Entry::Heading { .. }));
    }

    #[test]
    fn notes_come_last_and_never_repeat_or_say_nothing() {
        let report = report(include_str!("../../../default_config.toml"));
        let notes: Vec<&Row> = rows(&report).filter(|row| row.origin == Origin::Note).collect();
        for (index, note) in notes.iter().enumerate() {
            assert!(!notes[..index].contains(note), "{note:?}");
        }
        let last_binding = report.entries.iter().rposition(|entry| {
            matches!(entry, Entry::Row(row) if row.origin != Origin::Note)
        });
        let first_note = report.entries.iter().position(|entry| {
            matches!(entry, Entry::Row(row) if row.origin == Origin::Note)
        });
        if let (Some(last_binding), Some(first_note)) = (last_binding, first_note) {
            assert!(last_binding < first_note);
        }
    }

    #[test]
    fn the_space_key_is_named() {
        let report = report("[keybindings.common]\nsave = [\"space+x\"]\n");
        assert!(rows(&report).any(|row| row.keys.contains("Space x")));
    }

    #[test]
    fn items_skip_headings() {
        let report = report("");
        assert_eq!(report.entry_index(0), Some(1));
        assert!(report.entry_index(report.row_count()).is_none());
        assert!(matches!(report.entries[report.entry_index(report.row_count() - 1).unwrap()], Entry::Row(_)));
    }
}
