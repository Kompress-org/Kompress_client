use crate::config::binds::Config;
use crate::interaction::action::ResolvedAction;
use crate::picker::{PickerData, PickerEntry, PickerField, PickerHead, client_field_weights};
use crossterm::event::{KeyCode, KeyModifiers};
use tui_pages::KeyChord;

const NAME_COLUMN_WIDTH: usize = 28;
const BINDINGS_COLUMN_WIDTH: usize = 24;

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
    let mut entries = Vec::new();

    for info in action_registry.entries() {
        if seen_actions.iter().any(|action| action == &info.action) {
            continue;
        }
        seen_actions.push(info.action.clone());

        let bindings = keybindings_for_action(&effective_registry, &info.action);
        if bindings.is_empty() {
            continue;
        }

        let binding_text = bindings
            .iter()
            .map(|(_, sequence)| sequence.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let mode_text = bindings
            .iter()
            .map(|(mode, sequence)| format!("{mode}: {sequence}"))
            .collect::<Vec<_>>()
            .join(", ");
        let declared_modes = info.modes.join(", ");
        entries.push(
            PickerEntry::new(
                info.name,
                vec![
                    format!("Action: {}", info.name),
                    format!("Description: {}", info.description),
                    format!("Modes: {}", declared_modes),
                    format!("Bindings: {}", mode_text),
                ],
            )
            .with_fields(vec![
                PickerField::new("action", info.name),
                PickerField::new("description", info.description),
                PickerField::new("modes", declared_modes),
                PickerField::new("bindings", binding_text),
            ]),
        );
    }

    entries.sort_by(|a, b| a.label.cmp(&b.label));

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
    Ok(picker)
}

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
