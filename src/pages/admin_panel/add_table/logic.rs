// src/pages/admin_panel/add_table/logic.rs

use crate::config::binds::Config;
use crate::pages::admin_panel::add_table::outcome::AddTableOutcome;
use crate::pages::admin_panel::add_table::state::{AddTableFocus, AddTableState};
use crossterm::event::KeyEvent;

/// Thin wrapper around AddTableState::add_column_from_inputs
/// Returns Some(AddTableFocus) for compatibility with old call sites.
pub fn handle_add_column_action(
    add_table_state: &mut AddTableState,
    command_message: &mut String,
) -> Option<AddTableFocus> {
    if let Some(msg) = add_table_state.add_column_from_inputs() {
        *command_message = msg;
        // State sets focus internally; return it explicitly for old call sites
        return Some(add_table_state.current_focus);
    }
    None
}

/// Thin wrapper around AddTableState::delete_selected_items
pub fn handle_delete_selected_columns(add_table_state: &mut AddTableState) -> String {
    add_table_state
        .delete_selected_items()
        .unwrap_or_else(|| "No items selected for deletion".to_string())
}

pub fn decide_add_table_action(
    key_event: KeyEvent,
    config: &Config,
    state: &AddTableState,
) -> AddTableOutcome {
    if let Some(act) = config.get_general_action(key_event.code, key_event.modifiers) {
        match act.as_ref() {
            "select" => match state.current_focus {
                AddTableFocus::AddColumnButton => AddTableOutcome::AddColumn,
                AddTableFocus::SaveButton => AddTableOutcome::SaveTable,
                AddTableFocus::DeleteSelectedButton => AddTableOutcome::DeleteSelected,
                AddTableFocus::CancelButton => AddTableOutcome::Cancel,
                _ => AddTableOutcome::None,
            },
            "up" | "previous" => AddTableOutcome::FocusChanged("up".into()),
            "down" | "next" => AddTableOutcome::FocusChanged("down".into()),
            _ => AddTableOutcome::None,
        }
    } else {
        AddTableOutcome::None
    }
}
