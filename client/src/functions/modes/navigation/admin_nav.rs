// src/functions/modes/navigation/admin_nav.rs
use crate::state::pages::admin::{AdminFocus, AdminState};
use crate::state::app::state::AppState;
use crate::config::binds::config::Config;
use crate::state::app::buffer::{BufferState, AppView};
use crate::state::pages::add_table::{AddTableState, LinkDefinition};
use ratatui::widgets::ListState;
use crate::state::pages::add_logic::AddLogicState;

// Helper functions list_select_next and list_select_previous remain the same
fn list_select_next(list_state: &mut ListState, item_count: usize) {
    if item_count == 0 {
        list_state.select(None);
        return;
    }
    let i = match list_state.selected() {
        Some(i) => if i >= item_count - 1 { 0 } else { i + 1 },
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
        Some(i) => if i == 0 { item_count - 1 } else { i - 1 },
        None => if item_count > 0 { item_count - 1 } else { 0 },
    };
    list_state.select(Some(i));
}

pub fn handle_admin_navigation(
    key: crossterm::event::KeyEvent,
    config: &Config,
    app_state: &mut AppState,
    admin_state: &mut AdminState,
    buffer_state: &mut BufferState,
    command_message: &mut String,
) -> bool {
    let action = config.get_general_action(key.code, key.modifiers).map(String::from);
    let current_focus = admin_state.current_focus;
    let profile_count = app_state.profile_tree.profiles.len();
    let mut handled = false;

    match current_focus {
        AdminFocus::ProfilesPane => {
            match action.as_deref() {
                Some("select") => {
                    admin_state.current_focus = AdminFocus::InsideProfilesList;
                    if !app_state.profile_tree.profiles.is_empty() {
                        if admin_state.profile_list_state.selected().is_none() {
                            admin_state.profile_list_state.select(Some(0));
                        }
                    }
                    *command_message = "Navigating profiles. Use Up/Down. Esc to exit.".to_string();
                    handled = true;
                }
                Some("next_option") | Some("move_down") => { // move_down acts as next_option
                    admin_state.current_focus = AdminFocus::Tables;
                    *command_message = "Focus: Tables Pane".to_string();
                    handled = true;
                }
                Some("previous_option") | Some("move_up") => { // move_up acts as previous_option
                    admin_state.current_focus = AdminFocus::Button3; // Cycle to last button
                    *command_message = "Focus: Button 3".to_string();
                    handled = true;
                }
                // If move_up/move_down were not explicitly for pane nav,
                // they would be caught here if not handled above.
                // But since we want them for pane nav, this is fine.
                _ => handled = false,
            }
        }

        AdminFocus::InsideProfilesList => {
            match action.as_deref() {
                Some("move_up") => { // Only item navigation here
                    if profile_count > 0 {
                        list_select_previous(&mut admin_state.profile_list_state, profile_count);
                        *command_message = "".to_string();
                        handled = true;
                    }
                }
                Some("move_down") => { // Only item navigation here
                    if profile_count > 0 {
                        list_select_next(&mut admin_state.profile_list_state, profile_count);
                        *command_message = "".to_string();
                        handled = true;
                    }
                }
                Some("select") => {
                    admin_state.selected_profile_index = admin_state.profile_list_state.selected();
                    admin_state.selected_table_index = None;
                    if let Some(profile_idx) = admin_state.selected_profile_index {
                        if let Some(profile) = app_state.profile_tree.profiles.get(profile_idx) {
                            if !profile.tables.is_empty() {
                                admin_state.table_list_state.select(Some(0));
                            } else {
                                admin_state.table_list_state.select(None);
                            }
                        }
                    } else {
                        admin_state.table_list_state.select(None);
                    }
                    *command_message = format!(
                        "Profile '{}' set as active.",
                        admin_state.get_selected_profile_name().unwrap_or(&"N/A".to_string())
                    );
                    handled = true;
                }
                Some("exit_table_scroll") => { // 'esc'
                    admin_state.current_focus = AdminFocus::ProfilesPane;
                    *command_message = "Focus: Profiles Pane".to_string();
                    handled = true;
                }
                // next_option & previous_option are NOT handled here to enforce 'esc' first
                _ => handled = false,
            }
        }

        AdminFocus::Tables => {
            match action.as_deref() {
                Some("select") => {
                    admin_state.current_focus = AdminFocus::InsideTablesList;
                    let current_profile_idx = admin_state.selected_profile_index
                        .or_else(|| admin_state.profile_list_state.selected());
                    if let Some(profile_idx) = current_profile_idx {
                        if let Some(profile) = app_state.profile_tree.profiles.get(profile_idx) {
                             if !profile.tables.is_empty() {
                                if admin_state.table_list_state.selected().is_none() {
                                    admin_state.table_list_state.select(Some(0));
                                }
                             } else {
                                admin_state.table_list_state.select(None);
                             }
                        } else {
                            admin_state.table_list_state.select(None);
                        }
                    } else {
                        admin_state.table_list_state.select(None);
                         *command_message = "Select a profile first to view its tables.".to_string();
                    }
                    if admin_state.current_focus == AdminFocus::InsideTablesList && !admin_state.table_list_state.selected().is_none() {
                        *command_message = "Navigating tables. Use Up/Down. Esc to exit.".to_string();
                    } else if admin_state.table_list_state.selected().is_none() {
                        // If no tables, or no profile, don't enter InsideTablesList or revert
                         if current_profile_idx.is_none() {
                            *command_message = "No profile selected to view tables.".to_string();
                         } else {
                            *command_message = "No tables in selected profile.".to_string();
                         }
                         admin_state.current_focus = AdminFocus::Tables; // Stay on Tables pane
                    }
                    handled = true;
                }
                Some("previous_option") | Some("move_up") => { // move_up acts as previous_option
                    admin_state.current_focus = AdminFocus::ProfilesPane;
                    *command_message = "Focus: Profiles Pane".to_string();
                    handled = true;
                }
                Some("next_option") | Some("move_down") => { // move_down acts as next_option
                    admin_state.current_focus = AdminFocus::Button1;
                    *command_message = "Focus: Add Logic Button".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }

        AdminFocus::InsideTablesList => {
            match action.as_deref() {
                Some("move_up") => { // Only item navigation
                    let current_profile_idx = admin_state.selected_profile_index
                        .or_else(|| admin_state.profile_list_state.selected());
                    if let Some(p_idx) = current_profile_idx {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            if !profile.tables.is_empty() {
                                list_select_previous(&mut admin_state.table_list_state, profile.tables.len());
                                *command_message = "".to_string();
                                handled = true;
                            } else {
                                *command_message = "No tables to navigate.".to_string();
                                handled = true;
                            }
                        }
                    } else {
                        *command_message = "No active profile for tables.".to_string();
                        handled = true;
                    }
                }
                Some("move_down") => { // Only item navigation
                    let current_profile_idx = admin_state.selected_profile_index
                        .or_else(|| admin_state.profile_list_state.selected());
                    if let Some(p_idx) = current_profile_idx {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                             if !profile.tables.is_empty() {
                                list_select_next(&mut admin_state.table_list_state, profile.tables.len());
                                *command_message = "".to_string();
                                handled = true;
                            } else {
                                *command_message = "No tables to navigate.".to_string();
                                handled = true;
                            }
                        }
                    } else {
                        *command_message = "No active profile for tables.".to_string();
                        handled = true;
                    }
                }
                Some("select") => {
                    admin_state.selected_table_index = admin_state.table_list_state.selected();
                    let table_name = admin_state.selected_profile_index
                         .or_else(|| admin_state.profile_list_state.selected())
                         .and_then(|p_idx| app_state.profile_tree.profiles.get(p_idx))
                         .and_then(|p| admin_state.selected_table_index.and_then(|t_idx| p.tables.get(t_idx)))
                         .map_or("N/A", |t| t.name.as_str());
                    *command_message = format!("Table '{}' set as active.", table_name);
                    handled = true;
                }
                Some("exit_table_scroll") => { // 'esc'
                    admin_state.current_focus = AdminFocus::Tables;
                    *command_message = "Focus: Tables Pane".to_string();
                    handled = true;
                }
                // next_option & previous_option are NOT handled here
                _ => handled = false,
            }
        }

        // --- Button Navigation ---
        // move_up/move_down on buttons will cycle through them or to adjacent panes (Tables/Profiles)
        AdminFocus::Button1 => {
            match action.as_deref() {
                Some("select") => { /* ... existing select logic ... */
                    let mut logic_state_profile_name = "None (Global)".to_string();
                    let mut selected_table_name_for_logic: Option<String> = None;
                    if let Some(p_idx) = admin_state.selected_profile_index {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            logic_state_profile_name = profile.name.clone();
                            if let Some(t_idx) = admin_state.selected_table_index {
                                if let Some(table) = profile.tables.get(t_idx) {
                                    selected_table_name_for_logic = Some(table.name.clone());
                                }
                            }
                        }
                    }
                    admin_state.add_logic_state = AddLogicState {
                        profile_name: logic_state_profile_name.clone(),
                        selected_table_name: selected_table_name_for_logic,
                        editor_keybinding_mode: config.editor.keybinding_mode.clone(),
                        ..AddLogicState::default()
                    };
                    buffer_state.update_history(AppView::AddLogic);
                    app_state.ui.focus_outside_canvas = false;
                    *command_message = "Opening Add Logic...".to_string();
                    handled = true;
                }
                Some("previous_option") | Some("move_up") => { // move_up from Button1 goes to Tables Pane
                    admin_state.current_focus = AdminFocus::Tables;
                    *command_message = "Focus: Tables Pane".to_string();
                    handled = true;
                }
                Some("next_option") | Some("move_down") => { // move_down from Button1 goes to Button2
                    admin_state.current_focus = AdminFocus::Button2;
                    *command_message = "Focus: Add Table Button".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }

        AdminFocus::Button2 => {
            match action.as_deref() {
                Some("select") => { /* ... existing select logic ... */
                     if let Some(p_idx) = admin_state.selected_profile_index {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            let selected_profile_name = profile.name.clone();
                            let available_links: Vec<LinkDefinition> = profile.tables.iter()
                                .map(|table| LinkDefinition {
                                    linked_table_name: table.name.clone(),
                                    is_required: false, selected: false,
                                }).collect();
                            admin_state.add_table_state = AddTableState {
                                profile_name: selected_profile_name, links: available_links,
                                ..AddTableState::default()
                            };
                            buffer_state.update_history(AppView::AddTable);
                            app_state.ui.focus_outside_canvas = false;
                            *command_message = format!("Opening Add Table for profile '{}'...", admin_state.add_table_state.profile_name);
                            handled = true;
                        } else {
                             *command_message = "Error: Selected profile index out of bounds.".to_string();
                             handled = true;
                        }
                    } else {
                        *command_message = "Please select a profile ([*]) first to add a table.".to_string();
                        handled = true;
                    }
                }
                Some("previous_option") | Some("move_up") => { // move_up from Button2 goes to Button1
                    admin_state.current_focus = AdminFocus::Button1;
                    *command_message = "Focus: Add Logic Button".to_string();
                    handled = true;
                }
                Some("next_option") | Some("move_down") => { // move_down from Button2 goes to Button3
                    admin_state.current_focus = AdminFocus::Button3;
                    *command_message = "Focus: Change Table Button".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }

        AdminFocus::Button3 => {
            match action.as_deref() {
                Some("select") => {
                    *command_message = "Action: Change Table (Not Implemented)".to_string();
                    handled = true;
                }
                Some("previous_option") | Some("move_up") => { // move_up from Button3 goes to Button2
                    admin_state.current_focus = AdminFocus::Button2;
                    *command_message = "Focus: Add Table Button".to_string();
                    handled = true;
                }
                Some("next_option") | Some("move_down") => { // move_down from Button3 goes to Profiles Pane
                    admin_state.current_focus = AdminFocus::ProfilesPane;
                    *command_message = "Focus: Profiles Pane".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }
    }
    handled
}
