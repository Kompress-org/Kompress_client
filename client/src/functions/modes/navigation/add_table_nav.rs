// src/functions/modes/navigation/add_table_nav.rs
use crate::config::binds::config::Config;
use crate::state::{
    app::state::AppState,
    pages::add_table::{AddTableFocus, AddTableState},
};
use crossterm::event::{KeyEvent};
use ratatui::widgets::TableState; // Import TableState

/// Handles navigation events specifically for the Add Table view.
/// Returns true if the event was handled, false otherwise.
pub fn handle_add_table_navigation(
    key: KeyEvent,
    config: &Config,
    _app_state: &AppState, // Keep for potential future use (e.g., checking permissions)
    add_table_state: &mut AddTableState,
    command_message: &mut String,
) -> bool {
    let action = config.get_general_action(key.code, key.modifiers);
    let current_focus = add_table_state.current_focus;
    let mut handled = true; // Assume handled unless logic determines otherwise

    match action.as_deref() {
        // --- Vertical Navigation (Up/Down) ---
        Some("move_up") => {
            let mut new_focus = current_focus; // Start with current focus
            match current_focus {
                AddTableFocus::InputTableName => new_focus = AddTableFocus::CancelButton, // Wrap top
                AddTableFocus::InputColumnName => new_focus = AddTableFocus::InputTableName,
                AddTableFocus::InputColumnType => new_focus = AddTableFocus::InputColumnName,
                AddTableFocus::AddColumnButton => new_focus = AddTableFocus::InputColumnType,
                AddTableFocus::ColumnsTable => {
                    if !navigate_table_up(&mut add_table_state.column_table_state, add_table_state.columns.len()) {
                        new_focus = AddTableFocus::AddColumnButton; // Move focus up if at table top
                    }
                    // Keep focus on table while navigating within it
                }
                AddTableFocus::IndexesTable => {
                    if !navigate_table_up(&mut add_table_state.index_table_state, add_table_state.indexes.len()) {
                        new_focus = AddTableFocus::ColumnsTable; // Move focus up
                    }
                }
                AddTableFocus::LinksTable => {
                    if !navigate_table_up(&mut add_table_state.link_table_state, add_table_state.links.len()) {
                        new_focus = AddTableFocus::IndexesTable; // Move focus up
                    }
                }
                AddTableFocus::SaveButton => new_focus = AddTableFocus::LinksTable,
                AddTableFocus::CancelButton => new_focus = AddTableFocus::SaveButton,
            }
            add_table_state.current_focus = new_focus;
            *command_message = format!("Focus set to {:?}", add_table_state.current_focus);
        }
        Some("move_down") => {
            let mut new_focus = current_focus; // Start with current focus
            match current_focus {
                AddTableFocus::InputTableName => new_focus = AddTableFocus::InputColumnName,
                AddTableFocus::InputColumnName => new_focus = AddTableFocus::InputColumnType,
                AddTableFocus::InputColumnType => new_focus = AddTableFocus::AddColumnButton,
                AddTableFocus::AddColumnButton => new_focus = AddTableFocus::ColumnsTable,
                AddTableFocus::ColumnsTable => {
                    if !navigate_table_down(&mut add_table_state.column_table_state, add_table_state.columns.len()) {
                        new_focus = AddTableFocus::IndexesTable; // Move focus down if at table bottom
                    }
                    // Keep focus on table while navigating within it
                }
                AddTableFocus::IndexesTable => {
                    if !navigate_table_down(&mut add_table_state.index_table_state, add_table_state.indexes.len()) {
                        new_focus = AddTableFocus::LinksTable; // Move focus down
                    }
                }
                AddTableFocus::LinksTable => {
                    if !navigate_table_down(&mut add_table_state.link_table_state, add_table_state.links.len()) {
                        new_focus = AddTableFocus::SaveButton; // Move focus down
                    }
                }
                AddTableFocus::SaveButton => new_focus = AddTableFocus::CancelButton,
                AddTableFocus::CancelButton => new_focus = AddTableFocus::InputTableName, // Wrap bottom
            }
            add_table_state.current_focus = new_focus;
            *command_message = format!("Focus set to {:?}", add_table_state.current_focus);
        }

        // --- Horizontal Navigation (Left/Right) ---
        Some("next_option") => { // 'l' or Right
            add_table_state.current_focus = match current_focus {
                AddTableFocus::SaveButton => AddTableFocus::CancelButton,
                _ => current_focus, // No change for others yet
            };
            *command_message = format!("Focus set to {:?}", add_table_state.current_focus);
        }
        Some("previous_option") => { // 'h' or Left
            add_table_state.current_focus = match current_focus {
                AddTableFocus::CancelButton => AddTableFocus::SaveButton,
                _ => current_focus, // No change for others yet
            };
            *command_message = format!("Focus set to {:?}", add_table_state.current_focus);
        }

        // --- Tab / Shift+Tab Navigation ---
        Some("next_field") => { // Tab
            add_table_state.current_focus = match current_focus {
                AddTableFocus::InputTableName => AddTableFocus::InputColumnName,
                AddTableFocus::InputColumnName => AddTableFocus::InputColumnType,
                AddTableFocus::InputColumnType => AddTableFocus::AddColumnButton,
                AddTableFocus::AddColumnButton => AddTableFocus::ColumnsTable,
                AddTableFocus::ColumnsTable => AddTableFocus::IndexesTable,
                AddTableFocus::IndexesTable => AddTableFocus::LinksTable,
                AddTableFocus::LinksTable => AddTableFocus::SaveButton,
                AddTableFocus::SaveButton => AddTableFocus::CancelButton,
                AddTableFocus::CancelButton => AddTableFocus::InputTableName, // Wrap
            };
            *command_message = format!("Focus set to {:?}", add_table_state.current_focus);
        }
        Some("prev_field") => { // Shift+Tab
            add_table_state.current_focus = match current_focus {
                AddTableFocus::InputTableName => AddTableFocus::CancelButton, // Wrap
                AddTableFocus::InputColumnName => AddTableFocus::InputTableName,
                AddTableFocus::InputColumnType => AddTableFocus::InputColumnName,
                AddTableFocus::AddColumnButton => AddTableFocus::InputColumnType,
                AddTableFocus::ColumnsTable => AddTableFocus::AddColumnButton,
                AddTableFocus::IndexesTable => AddTableFocus::ColumnsTable,
                AddTableFocus::LinksTable => AddTableFocus::IndexesTable,
                AddTableFocus::SaveButton => AddTableFocus::LinksTable,
                AddTableFocus::CancelButton => AddTableFocus::SaveButton,
            };
            *command_message = format!("Focus set to {:?}", add_table_state.current_focus);
        }

        // --- Selection ---
        Some("select") => {
            match current_focus {
                AddTableFocus::AddColumnButton => {
                    *command_message = "Action: Add Column (Not Implemented)".to_string();
                    // TODO: Implement logic to add column based on inputs
                    // Clear input fields, add to columns list, mark unsaved changes
                    // add_table_state.add_column(); // Example method call
                }
                AddTableFocus::SaveButton => {
                    *command_message = "Action: Save Table (Not Implemented)".to_string();
                    // TODO: Implement logic to save table (e.g., call API)
                    // Mark changes as saved
                    // add_table_state.save_table(); // Example method call
                }
                AddTableFocus::CancelButton => {
                    *command_message = "Action: Cancel Add Table".to_string();
                    // TODO: Implement logic to navigate back (e.g., update AppView history)
                    // Maybe show a confirmation dialog if there are unsaved changes
                    // buffer_state.go_back(); // Example call
                }
                // Selecting input fields usually means entering Edit mode (handled elsewhere)
                // Selecting tables might mean focusing on them for editing/deletion (TODO)
                AddTableFocus::ColumnsTable => {
                     if let Some(index) = add_table_state.column_table_state.selected() {
                         *command_message = format!("Selected column index {}", index);
                         // TODO: Add logic for editing/deleting selected column
                     } else {
                         *command_message = "No column selected".to_string();
                     }
                }
                 AddTableFocus::IndexesTable => {
                     if let Some(index) = add_table_state.index_table_state.selected() {
                         *command_message = format!("Selected index index {}", index);
                         // TODO: Add logic for editing/deleting selected index
                     } else {
                          *command_message = "No index selected".to_string();
                     }
                 }
                 AddTableFocus::LinksTable => {
                     if let Some(index) = add_table_state.link_table_state.selected() {
                         *command_message = format!("Selected link index {}", index);
                         // TODO: Add logic for editing/deleting selected link
                     } else {
                          *command_message = "No link selected".to_string();
                     }
                 }
                _ => {
                    // For InputTableName, InputColumnName, InputColumnType,
                    // the main event loop should handle 'select' by potentially
                    // switching to Edit mode if not already in it.
                    // We don't need specific logic here for that.
                    *command_message = format!("Select on {:?}", current_focus);
                    handled = false; // Let main loop handle edit mode toggle maybe
                }
            }
        }

        // --- Other General Keys (Ignore for add_table nav) ---
        Some("toggle_sidebar") | Some("toggle_buffer_list") => {
            handled = false; // Let global handler manage these
        }

        // --- No matching action ---
        _ => handled = false, // Event not handled by add_table navigation
    }

    // If focus changed TO a table, select the first row if nothing is selected
    if handled && current_focus != add_table_state.current_focus {
        match add_table_state.current_focus {
            AddTableFocus::ColumnsTable if add_table_state.column_table_state.selected().is_none() && !add_table_state.columns.is_empty() => {
                add_table_state.column_table_state.select(Some(0));
            }
            AddTableFocus::IndexesTable if add_table_state.index_table_state.selected().is_none() && !add_table_state.indexes.is_empty() => {
                add_table_state.index_table_state.select(Some(0));
            }
             AddTableFocus::LinksTable if add_table_state.link_table_state.selected().is_none() && !add_table_state.links.is_empty() => {
                add_table_state.link_table_state.select(Some(0));
            }
            _ => {} // No action needed for other focus states
        }
    }

    handled
}


// Helper function for navigating up within a table state
// Returns true if navigation happened within the table, false if it reached the top
fn navigate_table_up(table_state: &mut TableState, item_count: usize) -> bool {
    if item_count == 0 { return false; } // Cannot navigate empty table
    let current_selection = table_state.selected();
    match current_selection {
        Some(index) => {
            if index > 0 {
                table_state.select(Some(index - 1));
                true // Moved up within table
            } else {
                false // Was at the top
            }
        }
        None => {
            // If nothing selected, moving up could select the last item
            table_state.select(Some(item_count - 1));
            true
        }
    }
}

// Helper function for navigating down within a table state
// Returns true if navigation happened within the table, false if it reached the bottom
fn navigate_table_down(table_state: &mut TableState, item_count: usize) -> bool {
     if item_count == 0 { return false; } // Cannot navigate empty table
    let current_selection = table_state.selected();
    match current_selection {
        Some(index) => {
            if index < item_count - 1 {
                table_state.select(Some(index + 1));
                true // Moved down within table
            } else {
                false // Was at the bottom
            }
        }
        None => {
             // If nothing selected, moving down could select the first item
             table_state.select(Some(0));
             true
        }
    }
}

