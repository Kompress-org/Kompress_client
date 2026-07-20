use crate::interaction::action::ResolvedAction;
use crate::interaction::actions::action_registry;
use crossterm::event::KeyCode;
use tui_pages::{InputHint, KeyChord, KeyMenuData, KeyMenuEntry, TuiPagesStatus};

/// Persistent application data rendered in the same bottom-right surface as
/// keybinding hints.
///
/// Keep this value in application state and push rows into it wherever the
/// displayed data is produced. The renderer automatically shows a non-empty
/// menu; keybinding hints are drawn after it and therefore take visual
/// priority while a key sequence is in progress.
#[derive(Debug, Clone)]
pub struct DataMenu {
    data: KeyMenuData,
}

impl DataMenu {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            data: KeyMenuData::new(title, std::iter::empty::<(String, String)>()),
        }
    }

    /// Add one row. A first row makes the data menu visible automatically.
    pub fn push(&mut self, label: impl Into<String>, value: impl Into<String>) {
        self.data.entries.push(KeyMenuEntry::new(label, value));
    }

    pub fn clear(&mut self) {
        self.data.entries.clear();
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.data.title = title.into();
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn as_key_menu(&self) -> &KeyMenuData {
        &self.data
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

pub fn from_input_hints(
    prefix: &[KeyChord],
    hints: &[InputHint<ResolvedAction>],
) -> KeyMenuData {
    let registry = action_registry();
    let mut entries = hints
        .iter()
        .map(|hint| {
            let label = chord_label(&hint.key);
            let value = registry
                .entries()
                .iter()
                .find(|entry| entry.action == hint.action)
                .map(|entry| entry.description.to_string())
                .unwrap_or_else(|| hint.action.to_string());
            (label, value)
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| left.0.cmp(&right.0));

    let title = prefix
        .iter()
        .map(chord_label)
        .collect::<Vec<_>>()
        .join(" ");
    KeyMenuData::new(title, entries)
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
            InputHint {
                key: KeyChord::new(KeyCode::Char('p'), KeyModifiers::empty()),
                action: ResolvedAction::Keybind(KeybindAction::Buffer(
                    KeybindActionBuffer::PreviousBuffer,
                )),
            },
            InputHint {
                key: KeyChord::new(KeyCode::Char('n'), KeyModifiers::empty()),
                action: ResolvedAction::Keybind(KeybindAction::Buffer(
                    KeybindActionBuffer::NextBuffer,
                )),
            },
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
        let prefix = [KeyChord::new(
            KeyCode::Char('g'),
            KeyModifiers::empty(),
        )];
        let waiting = TuiPagesStatus::Waiting(vec![InputHint {
            key: KeyChord::new(KeyCode::Char('g'), KeyModifiers::empty()),
            action: ResolvedAction::Keybind(KeybindAction::Buffer(
                KeybindActionBuffer::NextBuffer,
            )),
        }]);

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
}
