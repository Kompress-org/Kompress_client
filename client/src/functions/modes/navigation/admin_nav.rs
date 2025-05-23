// src/functions/modes/navigation/admin_nav.rs

use crate::config::binds::config::Config;
use crate::state::{
    app::state::AppState,
    pages::admin::{AdminFocus, AdminState},
};
use crossterm::event::KeyEvent;
use crate::state::app::buffer::AppView;
use crate::state::app::buffer::BufferState;
use crate::state::pages::add_table::{AddTableState, LinkDefinition};
use crate::state::pages::add_logic::AddLogicState;
use ratatui::widgets::ListState;

// --- Helper functions for ListState navigation (similar to TableState) ---
fn list_select_next(list_state: &mut ListState, item_count: usize) {
    if item_count == 0 {
        list_state.select(None);
        return;
    }
    let i = match list_state.selected() {
        Some(i) => {
            if i >= item_count - 1 { 0 } else { i + 1 }
        }
        None => 0,
    };
    list_state.select(Some(i));
}

fn list_select_previous(list_state: &mut ListState, item_count: usize) {
    if item_count == 0 {
        list_state.select(None);
        return;
    }
    let i = match list_state.selected() {
        Some(i) => {
            if i == 0 { item_count - 1 } else { i - 1 }
        }
        None => item_count - 1, // Select last if nothing was selected
    };
    list_state.select(Some(i));
}


/// Handles navigation events specifically for the Admin Panel view.
/// Returns true if the event was handled, false otherwise.
pub fn handle_admin_navigation(
    key: KeyEvent,
    config: &Config,
    app_state: &mut AppState,
    admin_state: &mut AdminState,
    buffer_state: &mut BufferState,
    command_message: &mut String,
) -> bool {
    let action = config.get_general_action(key.code, key.modifiers).map(String::from); // Clone action string
    let current_focus = admin_state.current_focus;
    let profile_count = app_state.profile_tree.profiles.len();
    let mut new_focus = current_focus; // Start with current focus
    let mut handled = true; // Assume handled unless logic says otherwise

    match action.as_deref() {
        // --- Vertical Navigation (Up/Down) ---
        Some("move_up") => {
            match current_focus {
                AdminFocus::Profiles => {
                    if profile_count > 0 {
                        admin_state.previous_profile(profile_count);
                        *command_message = "Navigated profiles list".to_string();
                    }
                }
                AdminFocus::Tables => {
                    *command_message = "Press Enter to select and scroll tables".to_string();
                }
                AdminFocus::InsideTablesList => {
                    if let Some(p_idx) = admin_state.profile_list_state.selected().or(admin_state.selected_profile_index) {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            list_select_previous(&mut admin_state.table_list_state, profile.tables.len());
                        }
                    }
                }
                AdminFocus::Button1 | AdminFocus::Button2 | AdminFocus::Button3 => {}
            }
        }
        Some("move_down") => {
            match current_focus {
                AdminFocus::Profiles => {
                    if profile_count > 0 {
                        admin_state.next_profile(profile_count);
                        *command_message = "Navigated profiles list".to_string();
                    }
                }
                AdminFocus::Tables => {
                    *command_message = "Press Enter to select and scroll tables".to_string();
                }
                AdminFocus::InsideTablesList => {
                    if let Some(p_idx) = admin_state.profile_list_state.selected().or(admin_state.selected_profile_index) {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            list_select_next(&mut admin_state.table_list_state, profile.tables.len());
                        }
                    }
                }
                AdminFocus::Button1 | AdminFocus::Button2 | AdminFocus::Button3 => {}
            }
        }
        // --- Horizontal Navigation (Focus Change) ---
        Some("next_option") | Some("previous_option") => {
            let old_focus = admin_state.current_focus;
            let is_next = action.as_deref() == Some("next_option");

            admin_state.current_focus = match old_focus {
                AdminFocus::Profiles => if is_next { AdminFocus::Tables } else { AdminFocus::Button3 },
                AdminFocus::Tables => if is_next { AdminFocus::Button1 } else { AdminFocus::Profiles },
                AdminFocus::Button1 => if is_next { AdminFocus::Button2 } else { AdminFocus::Tables },
                AdminFocus::Button2 => if is_next { AdminFocus::Button3 } else { AdminFocus::Button1 },
                AdminFocus::Button3 => if is_next { AdminFocus::Profiles } else { AdminFocus::Button2 },
                AdminFocus::InsideTablesList => old_focus,
            };

            new_focus = admin_state.current_focus; // Update new_focus after changing admin_state.current_focus
            *command_message = format!("Focus set to {:?}", new_focus);
            if old_focus == AdminFocus::Profiles && new_focus == AdminFocus::Tables && is_next {
                 if let Some(profile_idx) = admin_state.profile_list_state.selected() {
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
            if old_focus == AdminFocus::Tables && new_focus != AdminFocus::Tables && old_focus != AdminFocus::InsideTablesList {
                 admin_state.table_list_state.select(None);
            }
            // No change needed for profile_list_state clearing here based on current logic
        }
        // --- Selection ---
        Some("select") => {
            match current_focus {
                AdminFocus::Profiles => {
                    if let Some(nav_idx) = admin_state.profile_list_state.selected() {
                        admin_state.selected_profile_index = Some(nav_idx);
                        new_focus = AdminFocus::Tables;
                        admin_state.table_list_state.select(None);
                        admin_state.selected_table_index = None;
                        if let Some(profile) = app_state.profile_tree.profiles.get(nav_idx) {
                            if !profile.tables.is_empty() {
                                admin_state.table_list_state.select(Some(0));
                            }
                        *command_message = format!("Selected profile: {}", app_state.profile_tree.profiles[nav_idx].name);
                        }
                    } else {
                        *command_message = "No profile selected".to_string();
                    }
                }
                AdminFocus::Tables => {
                    new_focus = AdminFocus::InsideTablesList;
                    if let Some(p_idx) = admin_state.profile_list_state.selected().or(admin_state.selected_profile_index) {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            if admin_state.table_list_state.selected().is_none() && !profile.tables.is_empty() {
                                admin_state.table_list_state.select(Some(0));
                            }
                        }
                    }
                    *command_message = "Entered Tables List (Select item with Enter, Exit with Esc)".to_string();
                }
                AdminFocus::InsideTablesList => {
                    if let Some(nav_idx) = admin_state.table_list_state.selected() {
                         admin_state.selected_table_index = Some(nav_idx);
                         let table_name = admin_state.profile_list_state.selected().or(admin_state.selected_profile_index)
                             .and_then(|p_idx| app_state.profile_tree.profiles.get(p_idx))
                             .and_then(|p| p.tables.get(nav_idx).map(|t| t.name.clone()))
                             .unwrap_or_else(|| "N/A".to_string());
                         *command_message = format!("Selected table: {}", table_name);
                     } else {
                         *command_message = "No table highlighted".to_string();
                     }
                }

                AdminFocus::Button1 => { // Add Logic
                    let mut logic_state_profile_name = "None (Global)".to_string();
                    let mut selected_table_id: Option<i64> = None;
                    let mut selected_table_name_for_logic: Option<String> = None;
                    if let Some(p_idx) = admin_state.selected_profile_index {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            logic_state_profile_name = profile.name.clone();
                            // Check for persistently selected table within this profile
                            if let Some(t_idx) = admin_state.selected_table_index {
                                if let Some(table) = profile.tables.get(t_idx) {
                                    selected_table_id = None;
                                    selected_table_name_for_logic = Some(table.name.clone());
                                    *command_message = format!("Adding logic for table: {}. CRITICAL: Table ID not found in profile tree response!", table.name);
                                } else {
                                     *command_message = format!("Selected table index {} out of bounds for profile '{}'. Logic will not be table-specific.", t_idx, profile.name);
                                }} else {
                                *command_message = format!("No table selected in profile '{}'. Logic will not be table-specific.", profile.name);
                           }
                        } else {
                            *command_message = "Error: Selected profile index out of bounds, associating with 'None'.".to_string();
                        }
                    } else {
                         *command_message = "No profile selected ([*]), associating Logic with 'None (Global)'.".to_string();
                         // Keep logic_state_profile_name as "None (Global)"
                    }

                    admin_state.add_logic_state = AddLogicState {
                        profile_name: logic_state_profile_name.clone(),
                        ..AddLogicState::default()
                    };
                    buffer_state.update_history(AppView::AddLogic);
                    app_state.ui.focus_outside_canvas = false;
                    // Command message might be overwritten if profile selection had an issue,
                    // so set the navigation message last if no error.
                    if !command_message.starts_with("Error:") && !command_message.contains("associating Logic with 'None (Global)'") {
                        *command_message = format!(
                            "Navigating to Add Logic for profile '{}'...",
                            logic_state_profile_name
                        );
                    } else if command_message.contains("associating Logic with 'None (Global)'") {
                        // Append to existing message
                         let existing_msg = command_message.clone();
                        *command_message = format!(
                            "{} Navigating to Add Logic...",
                            existing_msg
                        );
                    }
                }
                AdminFocus::Button2 => {
                   if let Some(p_idx) = admin_state.selected_profile_index {
                       if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                           let selected_profile_name = profile.name.clone();
                           let available_links: Vec<LinkDefinition> = profile
                               .tables
                               .iter()
                               .map(|table| LinkDefinition {
                                   linked_table_name: table.name.clone(),
                                   is_required: false,
                                   selected: false,
                               })
                               .collect();

                           let new_add_table_state = AddTableState {
                               profile_name: selected_profile_name,
                               links: available_links,
                               ..AddTableState::default()
                           };
                           admin_state.add_table_state = new_add_table_state;
                           buffer_state.update_history(AppView::AddTable);
                           app_state.ui.focus_outside_canvas = false;
                           *command_message = format!(
                               "Navigating to Add Table for profile '{}'...",
                               admin_state.add_table_state.profile_name
                           );
                       } else {
                           *command_message = "Error: Selected profile index out of bounds.".to_string();
                       }
                   } else {
                       *command_message = "Please select a profile ([*]) first.".to_string();
                   }
                }
                AdminFocus::Button3 => {
                    *command_message = "Action: Change Table (Not Implemented)".to_string();
                }
            }
        }
        Some("exit_table_scroll") => {
            match current_focus {
                AdminFocus::InsideTablesList => {
                    new_focus = AdminFocus::Tables;
                    admin_state.table_list_state.select(None);
                    *command_message = "Exited Tables List".to_string();
                }
                _ => handled = false,
            }
        }
        Some("toggle_sidebar") | Some("toggle_buffer_list") | Some("next_field") | Some("prev_field") => {
            handled = false;
        }
        _ => handled = false,
    }

    if handled && admin_state.current_focus != new_focus { // Check admin_state.current_focus
        admin_state.current_focus = new_focus;
        if command_message.is_empty() || command_message.starts_with("Focus set to") {
             *command_message = format!("Focus set to {:?}", admin_state.current_focus);
        }
    }

    handled
}
