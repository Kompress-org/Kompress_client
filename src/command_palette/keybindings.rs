use crate::config::binds::Config;
use crate::interaction::action::ResolvedAction;
use crate::picker::{
    ClientPickerExt, PickerData, PickerEntry, PickerField, PickerHead, client_field_weights,
};
use crossterm::event::{KeyCode, KeyModifiers};
use tui_pages::KeyChord;
use tui_pages::canvas::{ALL_ACTIONS, CanvasKeyAction, CanvasKeybindingProfile};

const NAME_COLUMN_WIDTH: usize = 28;
const BINDINGS_COLUMN_WIDTH: usize = 24;

/// One action as the reference shows it: its bindings from either layer, or
/// both.
///
/// The two layers bind by different mechanisms — the keymap dispatches
/// [`ResolvedAction`]s, the canvas profile handles editor verbs internally — but
/// a few names (`exit`, `select`, the movement intents) are vocabulary both
/// layers own. Those get one row carrying both sets of keys rather than a
/// dropped layer.
struct ActionRow {
    name: String,
    description: String,
    /// Modes the action declares in the keymap registry, whether or not bound.
    declared_modes: Vec<String>,
    /// `(mode, key sequence)` from the keymap layer.
    keymap: Vec<(String, String)>,
    /// `(mode, key sequence)` from the canvas profile.
    editor: Vec<(String, String)>,
}

impl ActionRow {
    fn layer(&self) -> &'static str {
        match (self.keymap.is_empty(), self.editor.is_empty()) {
            (false, false) => "keymap, editor",
            (false, true) => "keymap",
            _ => "editor",
        }
    }

    fn modes(&self) -> String {
        let mut modes = self.declared_modes.clone();
        for (mode, _) in self.keymap.iter().chain(&self.editor) {
            if !modes.contains(mode) {
                modes.push(mode.clone());
            }
        }
        modes.join(", ")
    }

    /// Every key sequence bound to this action, both layers, for the narrow
    /// column.
    fn bindings(&self) -> String {
        self.keymap
            .iter()
            .chain(&self.editor)
            .map(|(_, sequence)| sequence.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn into_entry(self) -> PickerEntry {
        let layer = self.layer().to_string();
        let modes = self.modes();
        let bindings = self.bindings();

        let mut preview = vec![
            format!("Action: {}", self.name),
            format!("Description: {}", self.description),
            format!("Layer: {layer}"),
            format!("Modes: {modes}"),
        ];
        if !self.keymap.is_empty() {
            preview.push(format!("Keymap bindings: {}", by_mode(&self.keymap)));
        }
        if !self.editor.is_empty() {
            preview.push(format!("Editor bindings: {}", by_mode(&self.editor)));
        }

        PickerEntry::new(self.name.as_str(), preview).with_fields(vec![
            PickerField::new("action", self.name.as_str()),
            PickerField::new("description", self.description.as_str()),
            PickerField::new("layer", layer),
            PickerField::new("modes", modes),
            PickerField::new("bindings", bindings),
        ])
    }
}

/// A canvas action and the `(mode, key sequence)` pairs bound to it.
struct CanvasBindings {
    action: &'static CanvasKeyAction,
    bindings: Vec<(String, String)>,
}

fn by_mode(bindings: &[(String, String)]) -> String {
    bindings
        .iter()
        .map(|(mode, sequence)| format!("{mode}: {sequence}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn build_picker(config: &Config) -> Result<PickerData, String> {
    let keybinding_toml = config
        .library_keybinding_toml()
        .map_err(|error| error.to_string())?;
    let keybinding_config = tui_pages::KeybindingConfig::from_toml(&keybinding_toml)
        .map_err(|error| error.to_string())?;
    let action_registry = crate::interaction::actions::action_registry();
    let (_store, effective_registry, _report) = tui_pages::BindingStore::with_user_config(
        &crate::interaction::actions::builtin_defaults(),
        &keybinding_config,
        &action_registry,
    )
    .map_err(|error| error.to_string())?;

    let mut seen_actions = Vec::<ResolvedAction>::new();
    let mut rows = Vec::<ActionRow>::new();

    for info in action_registry.entries() {
        if seen_actions.iter().any(|action| action == &info.action) {
            continue;
        }
        seen_actions.push(info.action.clone());

        let bindings = keybindings_for_action(&effective_registry, &info.action);
        if bindings.is_empty() {
            continue;
        }

        rows.push(ActionRow {
            name: info.name.to_string(),
            description: info.description.to_string(),
            declared_modes: info.modes.iter().map(|mode| mode.to_string()).collect(),
            keymap: bindings,
            editor: Vec::new(),
        });
    }

    // A few actions are canvas vocabulary the keymap also owns (`exit`,
    // `select`, `move_next`/`move_previous`). Those merge into the row the
    // keymap already produced, so the reference shows both layers' keys instead
    // of hiding one of them.
    for bound in canvas_bindings(&keybinding_config)? {
        let name = bound.action.as_str();
        match rows.iter_mut().find(|row| row.name == name) {
            Some(row) => row.editor = bound.bindings,
            None => rows.push(ActionRow {
                name: name.to_string(),
                description: bound.action.description().to_string(),
                declared_modes: Vec::new(),
                keymap: Vec::new(),
                editor: bound.bindings,
            }),
        }
    }

    rows.sort_by(|a, b| a.name.cmp(&b.name));
    let entries = rows.into_iter().map(ActionRow::into_entry).collect();

    let mut picker = PickerData::with_entries(entries)
        .with_field_weights(client_field_weights())
        .single_pane();
    picker.title = Some(crate::tr!("palette-keybindings-title"));
    picker.set_head(
        PickerHead::new()
            .field("name", "action")
            .width(NAME_COLUMN_WIDTH)
            .field("bindings", "bindings")
            .width(BINDINGS_COLUMN_WIDTH)
            .field("doc", "description")
            .flex(),
    );
    picker.query_placeholder = crate::tr!("palette-search-keybindings");
    picker.empty_preview = crate::tr!("palette-no-keybindings");
    picker.set_keybindings_mode();
    Ok(picker)
}

/// The editor's own actions, bound in the canvas profile rather than the keymap.
///
/// Most never appear in `action_registry`: the keymap cannot dispatch them, so
/// they are rebound through the `[canvas]` config section instead. Listing them
/// here is the only way they are discoverable — they are bound and usable, just
/// invisible to a keymap-shaped view.
///
fn canvas_bindings(
    keybinding_config: &tui_pages::KeybindingConfig,
) -> Result<Vec<CanvasBindings>, String> {
    let profile = CanvasKeybindingProfile::with_overrides_toml(
        keybinding_config.canvas_preset,
        &keybinding_config.canvas_overrides_toml,
    )
    .map_err(|error| error.to_string())?;

    let bound = profile.entries();
    let mut listed = Vec::new();

    for action in ALL_ACTIONS {
        let mut bindings = bound
            .iter()
            .filter(|entry| entry.action == *action)
            .map(|entry| {
                (
                    entry.mode.as_str().to_string(),
                    format_key_sequence(&key_strokes_to_chords(&entry.sequence)),
                )
            })
            .collect::<Vec<_>>();
        if bindings.is_empty() {
            continue;
        }
        bindings.sort();

        listed.push(CanvasBindings { action, bindings });
    }

    Ok(listed)
}

fn key_strokes_to_chords(sequence: &[tui_pages::canvas::KeyStroke]) -> Vec<KeyChord> {
    sequence
        .iter()
        .map(|stroke| KeyChord::new(stroke.code, stroke.modifiers))
        .collect()
}

/// The keymap action the selected row runs, if any.
///
/// `None` for an editor-only row: the canvas handles those verbs itself and the
/// keymap cannot dispatch them, so such a row is reference-only. The caller must
/// treat `None` as "nothing to run" and close the overlay, rather than falling
/// through to picker handling that belongs to other pickers entirely.
pub fn selected_action(picker: &PickerData) -> Option<ResolvedAction> {
    let action_name = picker
        .selected_entry()?
        .fields
        .iter()
        .find(|field| field.key == "action")
        .map(|field| field.value.as_str())?;

    crate::interaction::actions::action_registry().resolve(action_name)
}

fn keybindings_for_action(
    registry: &tui_pages::InputRegistry<ResolvedAction>,
    action: &ResolvedAction,
) -> Vec<(String, String)> {
    let mut bindings = Vec::new();
    for map in registry.maps.values() {
        for (sequence, bound_action) in &map.bindings {
            if bound_action == action {
                bindings.push((map.id.clone(), format_key_sequence(sequence)));
            }
        }
    }
    bindings.sort();
    bindings
}

fn format_key_sequence(sequence: &[KeyChord]) -> String {
    sequence
        .iter()
        .map(format_key_chord)
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_key_chord(chord: &KeyChord) -> String {
    let mut out = String::new();
    if chord.modifiers.contains(KeyModifiers::CONTROL) {
        out.push_str("Ctrl+");
    }
    if chord.modifiers.contains(KeyModifiers::ALT) {
        out.push_str("Alt+");
    }
    if chord.modifiers.contains(KeyModifiers::SHIFT) {
        out.push_str("Shift+");
    }

    match chord.code {
        KeyCode::Char(' ') => out.push_str("Space"),
        KeyCode::Char(c) => out.push(c),
        KeyCode::Enter => out.push_str("Enter"),
        KeyCode::Tab => out.push_str("Tab"),
        KeyCode::BackTab => out.push_str("BackTab"),
        KeyCode::Backspace => out.push_str("Backspace"),
        KeyCode::Esc => out.push_str("Esc"),
        KeyCode::Up => out.push_str("Up"),
        KeyCode::Down => out.push_str("Down"),
        KeyCode::Left => out.push_str("Left"),
        KeyCode::Right => out.push_str("Right"),
        other => out.push_str(&format!("{other:?}")),
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picker() -> PickerData {
        build_picker(&Config::default()).expect("default config builds a picker")
    }

    fn labels(picker: &PickerData) -> Vec<String> {
        picker
            .rows
            .entries()
            .iter()
            .map(|entry| entry.label.clone())
            .collect()
    }

    /// These are bound by the editor preset and usable, but live in the canvas
    /// profile rather than the keymap — so a keymap-only picker never showed
    /// them.
    #[test]
    fn lists_editor_actions_the_keymap_cannot_bind() {
        let labels = labels(&picker());

        for action in ["yank_selection", "paste_after", "operator_delete", "replace_char"] {
            assert!(
                labels.iter().any(|label| label == action),
                "{action} missing from the keybindings picker"
            );
        }
    }

    #[test]
    fn editor_actions_carry_prose_not_their_config_name() {
        let picker = picker();
        let entry = picker
            .rows
            .entries()
            .iter()
            .find(|entry| entry.label == "paste_after")
            .expect("paste_after is bound in the default preset");

        let description = entry
            .fields
            .iter()
            .find(|field| field.key == "description")
            .map(|field| field.value.clone())
            .expect("entry has a description field");

        assert_eq!(description, "paste after cursor");
    }

    #[test]
    fn keymap_actions_are_still_listed() {
        let labels = labels(&picker());
        assert!(labels.iter().any(|label| label == "nav_down"));
    }

    fn field(picker: &PickerData, label: &str, key: &str) -> String {
        picker
            .rows
            .entries()
            .iter()
            .find(|entry| entry.label == label)
            .unwrap_or_else(|| panic!("{label} is listed"))
            .fields
            .iter()
            .find(|field| field.key == key)
            .unwrap_or_else(|| panic!("{label} has a {key} field"))
            .value
            .clone()
    }

    /// `exit`, `select` and the movement intents are canvas vocabulary the
    /// keymap also binds, so both passes produce them. One row, not two — and
    /// not one layer silently dropped either.
    #[test]
    fn actions_owned_by_both_layers_are_listed_once_carrying_both() {
        let picker = picker();
        let labels = labels(&picker);

        for action in ["exit", "select", "move_next", "move_previous"] {
            let count = labels.iter().filter(|label| *label == action).count();
            assert_eq!(count, 1, "{action} listed {count} times");
            assert_eq!(
                field(&picker, action, "layer"),
                "keymap, editor",
                "{action} lost a layer"
            );
        }
    }

    /// Both layers' keys reach the row, so the reference is complete for an
    /// action the keymap and the canvas each bind differently.
    #[test]
    fn a_shared_action_shows_the_keys_of_both_layers() {
        let picker = picker();
        let preview = picker
            .rows
            .entries()
            .iter()
            .find(|entry| entry.label == "exit")
            .expect("exit is listed")
            .preview_lines
            .clone();

        assert!(
            preview.iter().any(|line| line.starts_with("Keymap bindings:")),
            "no keymap bindings in {preview:?}"
        );
        assert!(
            preview.iter().any(|line| line.starts_with("Editor bindings:")),
            "no editor bindings in {preview:?}"
        );
    }

    #[test]
    fn editor_only_rows_are_marked_as_such() {
        assert_eq!(field(&picker(), "paste_after", "layer"), "editor");
    }

    /// An editor-only row documents a binding the keymap cannot dispatch;
    /// activating it must resolve to nothing rather than to some other action.
    #[test]
    fn editor_only_rows_have_no_keymap_action_to_run() {
        let mut picker = picker();
        let index = picker
            .rows
            .entries()
            .iter()
            .position(|entry| entry.label == "paste_after")
            .expect("paste_after is listed");
        picker.rows.set_selected_source_index(Some(index));

        assert!(selected_action(&picker).is_none());
    }

    /// A row both layers own is still executable: the keymap half dispatches.
    #[test]
    fn shared_rows_still_resolve_to_their_keymap_action() {
        let mut picker = picker();
        let index = picker
            .rows
            .entries()
            .iter()
            .position(|entry| entry.label == "exit")
            .expect("exit is listed");
        picker.rows.set_selected_source_index(Some(index));

        assert!(selected_action(&picker).is_some());
    }
}
