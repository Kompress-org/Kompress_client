// src/functions/modes/navigation/admin_nav.rs

use crate::config::binds::config::Config;
use crate::state::{
    app::state::AppState,
    pages::admin::{AdminFocus, AdminState},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Handles navigation events specifically for the Admin Panel view.
/// Returns true if the event was handled, false otherwise.
pub fn handle_admin_navigation(
    key: KeyEvent,
    config: &Config,
    app_state: &AppState, // Read-only access needed for counts
    admin_state: &mut AdminState, // Mutable to change focus/selection
    command_message: &mut String,
) -> bool {
    let action = config.get_general_action(key.code, key.modifiers);
    let current_focus = admin_state.current_focus;
    let profile_count = app_state.profile_tree.profiles.len();

    match action {
        // --- Vertical Navigation (Up/Down) ---
        Some("move_up") => {
            match current_focus {
                AdminFocus::Profiles => {
                    if profile_count > 0 {
                        // Updates navigation state, resets table state
                        admin_state.previous_profile(profile_count);
                        *command_message = "Navigated profiles".to_string();
                    }
                }
                AdminFocus::Tables => {
                    // Updates table navigation state
                    if let Some(nav_profile_idx) = admin_state.profile_list_state.selected() {
                        if let Some(profile) = app_state.profile_tree.profiles.get(nav_profile_idx) {
                            let table_count = profile.tables.len();
                            if table_count > 0 {
                                admin_state.previous_table(table_count);
                                *command_message = "Navigated tables".to_string();
                            }
                        }
                    }
                }
            }
            true // Event handled
        }
        Some("move_down") => {
            match current_focus {
                AdminFocus::Profiles => {
                    if profile_count > 0 {
                        // Updates navigation state, resets table state
                        admin_state.next_profile(profile_count);
                        *command_message = "Navigated profiles".to_string();
                    }
                }
                AdminFocus::Tables => {
                    if let Some(nav_profile_idx) = admin_state.profile_list_state.selected() {
                        if let Some(profile) = app_state.profile_tree.profiles.get(nav_profile_idx) {
                            let table_count = profile.tables.len();
                            if table_count > 0 {
                                admin_state.next_table(table_count);
                                *command_message = "Navigated tables".to_string();
                            }
                        }
                    }
                }
            }
            true // Event handled
        }

        // --- Horizontal Navigation (Focus Change) ---
        Some("next_option") | Some("previous_option") => {
            let old_focus = admin_state.current_focus;
            admin_state.toggle_focus();
            let new_focus = admin_state.current_focus;
            *command_message = format!("Focus set to {:?}", new_focus);

            // If focus moved TO Tables, select the first item for navigation
            if old_focus == AdminFocus::Profiles && new_focus == AdminFocus::Tables {
                if let Some(profile_idx) = admin_state.profile_list_state.selected() { // Use nav state
                    if let Some(profile) = app_state.profile_tree.profiles.get(profile_idx) {
                        if !profile.tables.is_empty() {
                            admin_state.table_list_state.select(Some(0));
                        } else {
                            admin_state.table_list_state.select(None);
                        }
                    } else {
                         admin_state.table_list_state.select(None);
                    }
                } else {
                     admin_state.table_list_state.select(None);
                }
            }
            true // Event handled
        }

        // --- Selection ---
        Some("select") => {
            match current_focus {
                AdminFocus::Profiles => {
                    // Set the persistent selection to the currently navigated item
                    if let Some(nav_idx) = admin_state.profile_list_state.selected() {
                        admin_state.selected_profile_index = Some(nav_idx); // Set persistent selection

                        // Move focus to Tables
                        admin_state.toggle_focus(); // Move focus

                        // Select the first table for navigation highlight
                        admin_state.table_list_state.select(None); // Clear table nav first
                        admin_state.selected_table_index = None;   // Clear persistent table selection
                        if let Some(profile) = app_state.profile_tree.profiles.get(nav_idx) {
                                  if !profile.tables.is_empty() {
                                      // Set table nav highlight
                                      admin_state.table_list_state.select(Some(0));
                                  }
                              }

                        *command_message = format!("Selected profile idx {}, focus on Tables", nav_idx);
                    } else {
                        *command_message = "No profile selected".to_string();
                    }
                }
                AdminFocus::Tables => {
                    // Set the persistent selection to the currently navigated item
                    if let Some(nav_idx) = admin_state.table_list_state.selected() {
                         admin_state.selected_table_index = Some(nav_idx); // Set persistent selection
                         *command_message = format!("Selected table index {}", nav_idx);
                     } else {
                         *command_message = "No table highlighted".to_string();
                     }
                    // We don't change focus here for now.
                }
            }
            true // Event handled
        }

        // --- Other General Keys (Ignore for admin nav) ---
        Some("toggle_sidebar") | Some("toggle_buffer_list") | Some("next_field") | Some("prev_field") => {
            // These are handled globally or not applicable here.
            false
        }

        // --- No matching action ---
        _ => false, // Event not handled by admin navigation
    }
}

