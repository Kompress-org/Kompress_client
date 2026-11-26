// src/pages/keybindings/state.rs

use super::report::{Entry, Group, KeybindingsReport, Row, Source};
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::{ClientPageSpec, FocusTarget};
use crate::interaction::action::{KeybindAction, KeybindActionCommand, ResolvedAction};
use crate::state::app::state::AppState;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::widgets::TableState;
use std::collections::HashSet;
use tui_pages::{KeyChord, ModeId};

pub const KEYBINDINGS_SECTION: tui_pages::SectionId = tui_pages::SectionId(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, strum_macros::Display)]
pub enum KeysAction {
    Search,
    Problems,
    Config,
    Mode,
    Clear,
    Press,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpAction {
    Page(KeysAction),
    Fold,
    Back,
}

impl HelpAction {
    pub const ALL: &'static [(Self, &'static str)] = &[
        (Self::Page(KeysAction::Search), "keys_search"),
        (Self::Page(KeysAction::Problems), "keys_problems"),
        (Self::Page(KeysAction::Config), "keys_config"),
        (Self::Page(KeysAction::Mode), "keys_mode"),
        (Self::Fold, "select"),
        (Self::Page(KeysAction::Press), "keys_press"),
        (Self::Back, "exit"),
        (Self::Page(KeysAction::Clear), "keys_clear"),
    ];

    pub fn label(self) -> String {
        crate::tr!(match self {
            Self::Page(KeysAction::Search) => "keybindings-page-help-search",
            Self::Page(KeysAction::Problems) => "keybindings-page-help-problems",
            Self::Page(KeysAction::Config) => "keybindings-page-help-config",
            Self::Page(KeysAction::Mode) => "keybindings-page-help-mode",
            Self::Page(KeysAction::Clear) => "keybindings-page-help-clear",
            Self::Page(KeysAction::Press) => "keybindings-page-help-press",
            Self::Fold => "keybindings-page-help-fold",
            Self::Back => "keybindings-page-help-back",
        })
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Input {
    #[default]
    List,
    Search,
    Press(Vec<KeyChord>),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum ModeFilter {
    #[default]
    All,
    Mode(ModeId),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Toggle {
    #[default]
    Off,
    On,
}

impl Toggle {
    fn flip(&mut self) {
        *self = match self {
            Self::Off => Self::On,
            Self::On => Self::Off,
        };
    }
}

#[derive(Debug, Default)]
pub struct KeybindingsPageState {
    pub table: TableState,
    pub item: usize,
    pub query: String,
    pub input: Input,
    pub problems: Toggle,
    pub config: Toggle,
    pub mode: ModeFilter,
    pub folded: HashSet<Group>,
}

impl KeybindingsPageState {
    pub fn active(&self) -> bool {
        !self.query.is_empty()
            || self.problems == Toggle::On
            || self.config == Toggle::On
            || self.mode != ModeFilter::All
    }

    pub fn matches(&self, row: &Row) -> bool {
        let mode_matches = match &self.mode {
            ModeFilter::All => true,
            ModeFilter::Mode(mode) => row.mode == *mode,
        };
        (self.problems == Toggle::Off || row.problem().is_some())
            && (self.config == Toggle::Off || row.source == Source::Config)
            && mode_matches
            && self.query_matches(row)
    }

    fn query_matches(&self, row: &Row) -> bool {
        let keys = row.keys().to_lowercase();
        let name = row.name.to_lowercase();
        let description = row.description.to_lowercase();
        self.query.split_whitespace().all(|word| {
            let word = word.to_lowercase();
            name.contains(&word) || keys.contains(&word) || description.contains(&word)
        })
    }

    pub fn visible(&self, report: &KeybindingsReport) -> Vec<Entry> {
        let mut groups: Vec<(Group, Vec<usize>)> = Vec::new();
        for (index, row) in report.rows.iter().enumerate() {
            if !self.matches(row) {
                continue;
            }
            let group = if row.invalid { Group::Invalid } else { Group::Mode(row.mode.clone()) };
            match groups.iter_mut().find(|(existing, _)| *existing == group) {
                Some((_, rows)) => rows.push(index),
                None => groups.push((group, vec![index])),
            }
        }
        let mut entries = Vec::new();
        for (group, rows) in groups {
            entries.push(Entry::Heading { group: group.clone(), count: rows.len() });
            if self.active() || !self.folded.contains(&group) {
                entries.extend(rows.into_iter().map(Entry::Row));
            }
        }
        entries
    }

    pub fn shown(&self, report: &KeybindingsReport) -> usize {
        report.rows.iter().filter(|row| self.matches(row)).count()
    }

    pub fn clamp(&mut self, report: &KeybindingsReport, previous: Option<Entry>) {
        let entries = self.visible(report);
        let kept = previous.and_then(|entry| entries.iter().position(|other| *other == entry));
        self.item = kept.unwrap_or(self.item).min(entries.len().saturating_sub(1));
    }

    pub fn page_spec(&self, app: &AppState) -> ClientPageSpec {
        ClientPageSpec::new().section(KEYBINDINGS_SECTION, self.visible(&app.keybindings).len())
    }

    pub fn refresh(&self, app: &AppState) -> crate::focus_manager::FocusIntent {
        crate::focus_manager::register_page_and_enter_section(
            self.page_spec(app),
            KEYBINDINGS_SECTION,
            self.item,
        )
    }

    /// Search and press-a-key read keys before global routing sees them.
    pub fn captures_raw(&self) -> bool {
        self.input != Input::List
    }

    pub fn capture(&mut self, event: KeyEvent, report: &KeybindingsReport) {
        if event.kind == KeyEventKind::Release {
            return;
        }
        let previous = self.visible(report).get(self.item).cloned();
        match &mut self.input {
            Input::Search => self.capture_search(event),
            Input::Press(sequence) => {
                if event.code == KeyCode::Esc {
                    self.input = Input::List;
                } else {
                    extend_lookup(sequence, KeyChord::from_event(&event), report);
                }
            }
            Input::List => {}
        }
        let moved = matches!(event.code, KeyCode::Up | KeyCode::Down);
        self.clamp(report, if moved { None } else { previous });
    }

    fn capture_search(&mut self, event: KeyEvent) {
        let command = KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER;
        match event.code {
            KeyCode::Esc => {
                self.query.clear();
                self.input = Input::List;
            }
            KeyCode::Enter => self.input = Input::List,
            KeyCode::Backspace => {
                self.query.pop();
            }
            KeyCode::Up => self.item = self.item.saturating_sub(1),
            KeyCode::Down => self.item = self.item.saturating_add(1),
            KeyCode::Char(c) if !event.modifiers.intersects(command) => self.query.push(c),
            _ => {}
        }
    }

    /// Bindings for the pressed keys; `true` marks one that only starts with them.
    pub fn lookup<'a>(&self, report: &'a KeybindingsReport) -> Vec<(&'a Row, bool)> {
        let Input::Press(sequence) = &self.input else {
            return Vec::new();
        };
        if sequence.is_empty() {
            return Vec::new();
        }
        report
            .rows
            .iter()
            .filter(|row| !row.invalid && row.sequence.starts_with(sequence))
            .map(|row| (row, row.sequence.len() > sequence.len()))
            .collect()
    }

    fn apply(&mut self, action: KeysAction, report: &KeybindingsReport) {
        match action {
            KeysAction::Search => self.input = Input::Search,
            KeysAction::Press => self.input = Input::Press(Vec::new()),
            KeysAction::Problems => self.problems.flip(),
            KeysAction::Config => self.config.flip(),
            KeysAction::Mode => self.mode = next_mode(&self.mode, report),
            KeysAction::Clear => {
                self.query.clear();
                self.problems = Toggle::Off;
                self.config = Toggle::Off;
                self.mode = ModeFilter::All;
            }
        }
    }
}

fn next_mode(current: &ModeFilter, report: &KeybindingsReport) -> ModeFilter {
    let mut modes: Vec<&ModeId> = Vec::new();
    for row in report.rows.iter().filter(|row| !row.invalid) {
        if !modes.contains(&&row.mode) {
            modes.push(&row.mode);
        }
    }
    let next = match current {
        ModeFilter::All => modes.first(),
        ModeFilter::Mode(mode) => modes
            .iter()
            .position(|other| *other == mode)
            .and_then(|index| modes.get(index + 1)),
    };
    next.map_or(ModeFilter::All, |mode| ModeFilter::Mode((*mode).clone()))
}

/// Extends the sequence when that still leads to a binding, otherwise starts a
/// new lookup with this key.
pub fn extend_lookup(sequence: &mut Vec<KeyChord>, chord: KeyChord, report: &KeybindingsReport) {
    let mut extended = sequence.clone();
    extended.push(chord);
    let leads_somewhere = report
        .rows
        .iter()
        .any(|row| !row.invalid && row.sequence.starts_with(&extended));
    *sequence = if leads_somewhere { extended } else { vec![chord] };
}

impl ActionHandler for KeybindingsPageState {
    fn handle_action(
        &mut self,
        app: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        if let FocusTarget::SectionItem { section, item } = focus
            && *section == KEYBINDINGS_SECTION
        {
            self.item = *item;
        }
        let report = &app.keybindings;
        let previous = self.visible(report).get(self.item).cloned();
        match action {
            ResolvedAction::Intent(tui_pages::InteractionIntent::Exit) => {
                return Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer));
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                let Some(Entry::Heading { group, .. }) = &previous else {
                    return Ok(PageOutcome::continue_routing());
                };
                if !self.folded.remove(group) {
                    self.folded.insert(group.clone());
                }
            }
            ResolvedAction::Keybind(KeybindAction::CommandLine(KeybindActionCommand::Keys(action))) => {
                self.apply(*action, report);
            }
            _ => return Ok(PageOutcome::continue_routing()),
        }
        self.clamp(report, previous);
        Ok(crate::executor::handler::focus(self.refresh(app)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> KeybindingsReport {
        let source = "[keybindings.common]\nsave=['ctrl+s']\nquit=['ctrl+s']";
        KeybindingsReport::build(&toml::from_str(source).unwrap(), source, "")
    }

    #[test]
    fn combined_filters_query_and_ctrl_s() {
        let report = report();
        let mut state = KeybindingsPageState::default();
        state.query = "SAVE ctrl+s".into();
        state.config = Toggle::On;
        state.problems = Toggle::On;
        state.mode = ModeFilter::Mode(ModeId::borrowed("common"));
        let matches: Vec<_> = report.rows.iter().filter(|row| state.matches(row)).collect();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].name, "save");
        state.query.push_str(" nonexistent");
        assert_eq!(state.shown(&report), 0);
    }

    #[test]
    fn search_does_not_match_mode_names() {
        let report = report();
        let mut state = KeybindingsPageState::default();
        state.query = "common".into();
        let row = report.rows.iter().find(|row| row.mode.as_str() == "common" && row.name == "save").unwrap();
        assert!(!state.matches(row));
    }

    #[test]
    fn folds_filters_and_selection_clamping() {
        let report = report();
        let mut state = KeybindingsPageState::default();
        let open = state.visible(&report);
        let group = match &open[0] {
            Entry::Heading { group, .. } => group.clone(),
            Entry::Row(_) => panic!("the list starts with a heading"),
        };
        state.folded.insert(group);
        assert!(state.visible(&report).len() < open.len());

        state.query = "save".into();
        let visible = state.visible(&report);
        let binding = visible.into_iter().find(|entry| matches!(entry, Entry::Row(_))).unwrap();
        state.item = usize::MAX;
        state.clamp(&report, Some(binding.clone()));
        assert_eq!(state.visible(&report)[state.item], binding);

        state.query = "impossible_result".into();
        state.clamp(&report, None);
        assert_eq!(state.item, 0);
        assert!(state.visible(&report).is_empty());
    }

    #[test]
    fn lookup_sequence_extends_or_restarts_without_timeouts() {
        let raw = include_str!("../../../default_config.toml");
        let report = KeybindingsReport::build(&toml::from_str(raw).unwrap(), "", "");
        let mut sequence = Vec::new();
        for key in tui_pages::parse_binding("space+d+p") {
            extend_lookup(&mut sequence, key, &report);
        }
        assert_eq!(sequence, tui_pages::parse_binding("space+d+p"));
        let chord = tui_pages::parse_binding("ctrl+s")[0];
        extend_lookup(&mut sequence, chord, &report);
        assert_eq!(sequence, vec![chord]);

        let mut state = KeybindingsPageState::default();
        state.input = Input::Press(tui_pages::parse_binding("space"));
        assert!(state.lookup(&report).iter().any(|(_, prefix)| *prefix));
        state.capture(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &report);
        assert_eq!(state.input, Input::List);
    }

    #[test]
    fn search_captures_printable_keys_and_navigation() {
        let report = report();
        let mut state = KeybindingsPageState::default();
        state.input = Input::Search;
        for c in "pcmxkf: ".chars() {
            state.capture(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE), &report);
        }
        assert_eq!(state.query, "pcmxkf: ");
        assert_eq!(state.input, Input::Search);

        state.capture(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), &report);
        assert_eq!(state.input, Input::List);
        assert!(!state.query.is_empty());

        state.input = Input::Search;
        state.capture(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &report);
        assert!(state.query.is_empty());
        assert_eq!(state.input, Input::List);
    }

    #[test]
    fn defaults_preserve_navigation_in_every_preset_and_hints_follow_config() {
        use tui_pages::BuiltinNavigationPreset as Preset;
        for preset in [Preset::Vim, Preset::Helix, Preset::Emacs, Preset::Vscode] {
            let registry = crate::interaction::actions::builtin_defaults(preset).unwrap();
            for key in ["/", "p", "c", "m", "x", "f"] {
                let sequence = tui_pages::parse_binding(key);
                assert!(registry.match_action(&sequence, &["keybindings"]).is_some());
                assert!(registry.match_action(&sequence, &["general"]).is_none(), "{preset:?}: {key}");
            }
            for key in ["up", "down"] {
                let sequence = tui_pages::parse_binding(key);
                let modes = ["keybindings", "general", "global"];
                assert!(registry.match_action(&sequence, &modes).is_some());
            }
        }
        let source = "[keybindings.keybindings]\nkeys_search=['ctrl+y']";
        let report = KeybindingsReport::build(&toml::from_str(source).unwrap(), source, "");
        assert!(report.hints.contains(&(HelpAction::Page(KeysAction::Search), "Ctrl+y".into())));
    }
}
