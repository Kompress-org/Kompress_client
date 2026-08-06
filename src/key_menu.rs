use crate::interaction::action::ResolvedAction;
use crate::interaction::actions::action_registry;
use crossterm::event::KeyCode;
use tui_pages::{HintTarget, InputHint, KeyChord, KeyMenuData, KeyMenuEntry, TuiPagesStatus};

/// Persistent application data rendered in the same bottom-right surface as
/// keybinding hints.
///
/// Keep this value in application state and push rows into it wherever the
/// displayed data is produced. The renderer automatically shows a non-empty
/// menu; keybinding hints are drawn after it and therefore take visual
/// priority while a key sequence is in progress.
#[derive(Debug, Clone)]
pub struct DataMenu {
    manual_title: String,
    manual_entries: Vec<KeyMenuEntry>,
    automatic: Option<KeyMenuData>,
    rendered: KeyMenuData,
}

impl DataMenu {
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            manual_title: title.clone(),
            manual_entries: Vec::new(),
            automatic: None,
            rendered: KeyMenuData::new(title, std::iter::empty::<(String, String)>()),
        }
    }

    /// Add one row. A first row makes the data menu visible automatically.
    pub fn push(&mut self, label: impl Into<String>, value: impl Into<String>) {
        self.manual_entries.push(KeyMenuEntry::new(label, value));
        self.rebuild();
    }

    pub fn clear(&mut self) {
        self.manual_entries.clear();
        self.rebuild();
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.manual_title = title.into();
        self.rebuild();
    }

    /// Replace rows supplied automatically by the active typed Canvas field.
    /// Manual rows added through [`Self::push`] remain intact.
    pub(crate) fn set_automatic<L, V>(
        &mut self,
        title: impl Into<String>,
        entries: impl IntoIterator<Item = (L, V)>,
    ) where
        L: Into<String>,
        V: Into<String>,
    {
        self.automatic = Some(KeyMenuData::new(title, entries));
        self.rebuild();
    }

    pub(crate) fn clear_automatic(&mut self) {
        self.automatic = None;
        self.rebuild();
    }

    pub fn is_empty(&self) -> bool {
        self.rendered.is_empty()
    }

    pub fn as_key_menu(&self) -> &KeyMenuData {
        &self.rendered
    }

    fn rebuild(&mut self) {
        let mut entries = self
            .automatic
            .as_ref()
            .map(|menu| menu.entries.clone())
            .unwrap_or_default();
        entries.extend(self.manual_entries.iter().cloned());
        let title = self
            .automatic
            .as_ref()
            .filter(|menu| !menu.is_empty())
            .map(|menu| menu.title.clone())
            .unwrap_or_else(|| self.manual_title.clone());
        self.rendered = KeyMenuData::with_entries(title, entries);
    }
}

impl Default for DataMenu {
    fn default() -> Self {
        Self::new("Data")
    }
}

pub fn from_input_status(
    prefix: &[KeyChord],
    status: &TuiPagesStatus<ResolvedAction>,
) -> Option<KeyMenuData> {
    match status {
        TuiPagesStatus::Waiting(hints) if !hints.is_empty() => {
            Some(from_input_hints(prefix, hints))
        }
        _ => None,
    }
}

pub fn from_input_hints(prefix: &[KeyChord], hints: &[InputHint<ResolvedAction>]) -> KeyMenuData {
    let registry = action_registry();
    let mut entries = hints
        .iter()
        .map(|hint| {
            let label = chord_label(&hint.key);
            // Hints arrive from two layers under the same prefix: our own
            // bindings, described by the action registry, and the editor's
            // motions, which arrive already named by canvas.
            let value = match &hint.action {
                HintTarget::Action(action) => registry
                    .entries()
                    .iter()
                    .find(|entry| &entry.action == action)
                    .map(|entry| entry.description.to_string())
                    .unwrap_or_else(|| action.to_string()),
                HintTarget::Layer(name) => humanize_action_name(name),
            };
            (label, value)
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| left.0.cmp(&right.0));

    let title = prefix.iter().map(chord_label).collect::<Vec<_>>().join(" ");
    KeyMenuData::new(title, entries)
}

/// Turn a canvas action name (`"goto_first_nonwhitespace"`) into menu prose
/// (`"Goto first nonwhitespace"`). Canvas owns these actions and names them in
/// snake_case; the client only has to make them readable.
fn humanize_action_name(name: &str) -> String {
    let mut label = name.replace('_', " ");
    if let Some(first) = label.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    label
}

fn chord_label(chord: &KeyChord) -> String {
    if matches!(chord.code, KeyCode::Char(' ')) && chord.modifiers.is_empty() {
        String::from("Space")
    } else {
        chord.display_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interaction::action::{KeybindAction, KeybindActionBuffer};
    use crossterm::event::KeyModifiers;

    #[test]
    fn builds_sorted_label_value_rows_from_input_hints() {
        let hints = vec![
            InputHint::action(
                KeyChord::new(KeyCode::Char('p'), KeyModifiers::empty()),
                ResolvedAction::Keybind(KeybindAction::Buffer(
                    KeybindActionBuffer::PreviousBuffer,
                )),
            ),
            InputHint::action(
                KeyChord::new(KeyCode::Char('n'), KeyModifiers::empty()),
                ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::NextBuffer)),
            ),
        ];

        let menu = from_input_hints(
            &[
                KeyChord::new(KeyCode::Char(' '), KeyModifiers::empty()),
                KeyChord::new(KeyCode::Char('b'), KeyModifiers::empty()),
            ],
            &hints,
        );

        assert_eq!(menu.title, "Space b");
        assert_eq!(menu.entries[0].label, "n");
        assert_eq!(menu.entries[0].value, "Next buffer");
        assert_eq!(menu.entries[1].label, "p");
        assert_eq!(menu.entries[1].value, "Previous buffer");
    }

    #[test]
    fn input_status_only_builds_a_menu_while_waiting() {
        let prefix = [KeyChord::new(KeyCode::Char('g'), KeyModifiers::empty())];
        let waiting = TuiPagesStatus::Waiting(vec![InputHint::action(
            KeyChord::new(KeyCode::Char('g'), KeyModifiers::empty()),
            ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::NextBuffer)),
        )]);

        assert!(from_input_status(&prefix, &waiting).is_some());
        assert!(from_input_status(&prefix, &TuiPagesStatus::Waiting(Vec::new())).is_none());
        assert!(from_input_status(&prefix, &TuiPagesStatus::ActionHandled).is_none());
        assert!(from_input_status(&prefix, &TuiPagesStatus::Cancelled).is_none());
    }

    #[test]
    fn data_menu_becomes_visible_after_pushing_a_row() {
        let mut menu = DataMenu::new("Live data");

        assert!(menu.is_empty());
        menu.push("Rows", "42");

        assert!(!menu.is_empty());
        assert_eq!(menu.as_key_menu().title, "Live data");
        assert_eq!(menu.as_key_menu().entries[0].label, "Rows");
        assert_eq!(menu.as_key_menu().entries[0].value, "42");
    }

    #[test]
    fn automatic_rows_do_not_replace_manually_pushed_rows() {
        let mut menu = DataMenu::new("Application data");
        menu.push("Rows", "42");
        menu.set_automatic("Typed field", [("Source crate", "jiff")]);

        assert_eq!(menu.as_key_menu().title, "Typed field");
        assert_eq!(menu.as_key_menu().entries.len(), 2);
        assert_eq!(menu.as_key_menu().entries[0].label, "Source crate");
        assert_eq!(menu.as_key_menu().entries[1].label, "Rows");

        menu.clear_automatic();
        assert_eq!(menu.as_key_menu().title, "Application data");
        assert_eq!(menu.as_key_menu().entries.len(), 1);
        assert_eq!(menu.as_key_menu().entries[0].label, "Rows");
    }
}
