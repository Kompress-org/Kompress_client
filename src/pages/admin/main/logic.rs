// src/pages/admin/main/logic.rs
use crate::buffer::state::{AppView, BufferState};
use crate::config::binds::config::Config;
use crate::config::binds::EditorConfig;
use crate::navigation::{Page, Router};
use crate::pages::admin::AdminOutcome;
use crate::pages::admin::{AdminFocus, AdminState};
use crate::pages::admin_panel::add_logic;
use crate::pages::admin_panel::add_logic::state::{
    AddLogicFocus, AddLogicFormState, AddLogicState,
};
use crate::pages::admin_panel::add_table;
use crate::pages::admin_panel::add_table::state::{AddTableFormState, LinkDefinition};
use crate::state::app::state::AppState;
use crossterm::event::KeyEvent;
use ratatui::widgets::ListState;

// Helper functions list_select_next and list_select_previous remain the same
fn list_select_next(list_state: &mut ListState, item_count: usize) {
    if item_count == 0 {
        list_state.select(None);
        return;
    }
    let i = match list_state.selected() {
        Some(i) => {
            if i >= item_count - 1 {
                0
            } else {
                i + 1
            }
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
            if i == 0 {
                item_count - 1
            } else {
                i - 1
            }
        }
        None => {
            if item_count > 0 {
                item_count - 1
            } else {
                0
            }
        }
    };
    list_state.select(Some(i));
}

/// Pure decision logic: reads state + input → returns intent.
pub fn decide_admin_navigation_action(
    key: KeyEvent,
    config: &Config,
    admin_state: &AdminState,
) -> AdminOutcome {
    let action = config.get_general_action(key.code, key.modifiers);
    if action.is_none() {
        return AdminOutcome::None;
    }
    let action = action.unwrap();

    match admin_state.current_focus {
        AdminFocus::ProfilesPane | AdminFocus::InsideProfilesList => match action.as_ref() {
            "select" => {
                if let Some(selected_idx) = admin_state.profile_list_state.selected() {
                    AdminOutcome::ProfileSelected {
                        profile_name: admin_state
                            .profiles
                            .get(selected_idx)
                            .cloned()
                            .unwrap_or_default(),
                    }
                } else {
                    AdminOutcome::None
                }
            }
            "next_option" | "move_down" => AdminOutcome::FocusChanged("Tables Pane".into()),
            "previous_option" | "move_up" => {
                AdminOutcome::FocusChanged("At first focusable pane.".into())
            }
            _ => AdminOutcome::None,
        },
        AdminFocus::Tables | AdminFocus::InsideTablesList => match action.as_ref() {
            "select" => {
                if let (Some(pi), Some(ti)) = (
                    admin_state.selected_profile_index,
                    admin_state.selected_table_index,
                ) {
                    if let Some(profile_name) = admin_state.profiles.get(pi) {
                        AdminOutcome::TableSelected {
                            profile_name: profile_name.clone(),
                            table_name: format!("Table-{}", ti), // placeholder: later data-driven
                        }
                    } else {
                        AdminOutcome::None
                    }
                } else {
                    AdminOutcome::None
                }
            }
            "move_up" => AdminOutcome::FocusChanged("Profiles Pane".into()),
            "move_down" => AdminOutcome::FocusChanged("Buttons".into()),
            _ => AdminOutcome::None,
        },
        AdminFocus::Button1 => match action.as_ref() {
            "select" => {
                // Trigger a NavigateToAddLogic signal
                if let (Some(pi), Some(ti)) = (
                    admin_state.selected_profile_index,
                    admin_state.selected_table_index,
                ) {
                    let pname = admin_state.profiles.get(pi).cloned().unwrap_or_default();
                    let tname = format!("Table-{}", ti);
                    AdminOutcome::NavigateToAddLogic {
                        profile_name: pname,
                        table_name: tname,
                    }
                } else {
                    AdminOutcome::None
                }
            }
            _ => AdminOutcome::None,
        },
        AdminFocus::Button2 => match action.as_ref() {
            "select" => {
                if let Some(pi) = admin_state.selected_profile_index {
                    if let Some(pname) = admin_state.profiles.get(pi) {
                        AdminOutcome::NavigateToAddTable2 {
                            profile_name: pname.clone(),
                        }
                    } else {
                        AdminOutcome::None
                    }
                } else {
                    AdminOutcome::None
                }
            }
            _ => AdminOutcome::None,
        },
        _ => AdminOutcome::None,
    }
}

// TODO Later, you can move this into dispatcher’s main event handling once you fully remove god mutations from logic.rs.
pub fn execute_admin_navigation(
    outcome: AdminOutcome,
    app_state: &mut AppState,
    buffer_state: &mut BufferState,
    router: &mut Router,
    command_message: &mut String,
) {
    match outcome {
        AdminOutcome::FocusChanged(msg) => *command_message = msg,
        AdminOutcome::ProfileSelected { profile_name } => {
            // TODO this if needs decoupling
            if let Page::Admin(admin_state) = &mut router.current {
                // ensure persistent selection indexes reflect UI
                admin_state.selected_profile_index = admin_state.profile_list_state.selected();
                admin_state.current_focus = crate::pages::admin::AdminFocus::Tables;
            }
            app_state.selected_profile = Some(profile_name.clone());
            *command_message = format!("Profile '{}' selected.", profile_name);
        }
        AdminOutcome::TableSelected {
            profile_name,
            table_name,
        } => {
            // TODO this if also needs decoupling later on
            if let Page::Admin(admin_state) = &mut router.current {
                admin_state.selected_table_index = admin_state.table_list_state.selected();
                admin_state.current_focus = crate::pages::admin::AdminFocus::Button1;
            }
            *command_message = format!(
                "Table '{}' selected for profile '{}'",
                table_name, profile_name
            );
        }
        AdminOutcome::NavigateToAddTable { profile_name } => {
            let add_table_state = add_table::state::AddTableFormState::new(profile_name.clone());
            router.current = Page::AddTable(add_table_state);
            buffer_state.update_history(AppView::AddTable);
            *command_message = format!("Opening Add Table for '{}'", profile_name);
        }
        AdminOutcome::NavigateToAddTable2 { profile_name } => {
            use crate::pages::admin_panel::add_table2::state::AddTable2State;
            let add_table2_state = AddTable2State::new(profile_name.clone());
            router.current = Page::AddTable2(add_table2_state);
            buffer_state.update_history(AppView::AddTable2);
            *command_message = format!("Opening Add Table 2 for '{}'", profile_name);
        }
        AdminOutcome::NavigateToAddLogic {
            profile_name,
            table_name,
        } => {
            let cfg = crate::config::binds::config::Config::load().unwrap();
            let editor_conf = EditorConfig::default();
            let add_logic_form = add_logic::state::AddLogicFormState::new_with_table(
                &editor_conf,
                profile_name.clone(),
                None,
                table_name.clone(),
            );
            router.current = Page::AddLogic(add_logic_form);
            buffer_state.update_history(AppView::AddLogic);
            *command_message = format!("Add Logic for {}.{}", profile_name, table_name);
        }
        AdminOutcome::None => {}
    }
}

pub fn handle_admin_navigation(
    key: crossterm::event::KeyEvent,
    config: &Config,
    app_state: &mut AppState,
    buffer_state: &mut BufferState,
    router: &mut Router,
    command_message: &mut String,
) -> bool {
    let action = config
        .get_general_action(key.code, key.modifiers)
        .map(String::from);

    // Check if we're in admin page, but don't borrow mutably yet
    let is_admin = matches!(&router.current, Page::Admin(_));
    if !is_admin {
        return false;
    }

    // Get the current focus without borrowing mutably
    let current_focus = if let Page::Admin(admin_state) = &router.current {
        admin_state.current_focus
    } else {
        return false;
    };

    let profile_count = app_state.profile_tree.profiles.len();
    let mut handled = false;

    match current_focus {
        AdminFocus::ProfilesPane => {
            // Now we can borrow mutably since we're not reassigning router.current
            let Page::Admin(admin_state) = &mut router.current else {
                return false;
            };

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
                Some("next_option") | Some("move_down") => {
                    admin_state.current_focus = AdminFocus::Tables;
                    *command_message = "Focus: Tables Pane".to_string();
                    handled = true;
                }
                Some("previous_option") | Some("move_up") => {
                    *command_message = "At first focusable pane.".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }

        AdminFocus::InsideProfilesList => {
            let Page::Admin(admin_state) = &mut router.current else {
                return false;
            };

            match action.as_deref() {
                Some("move_up") => {
                    if profile_count > 0 {
                        list_select_previous(&mut admin_state.profile_list_state, profile_count);
                        *command_message = "".to_string();
                        handled = true;
                    }
                }
                Some("move_down") => {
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
                        admin_state
                            .get_selected_profile_name()
                            .unwrap_or(&"N/A".to_string())
                    );
                    handled = true;
                }
                Some("exit_table_scroll") => {
                    admin_state.current_focus = AdminFocus::ProfilesPane;
                    *command_message = "Focus: Profiles Pane".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }

        AdminFocus::Tables => {
            let Page::Admin(admin_state) = &mut router.current else {
                return false;
            };

            match action.as_deref() {
                Some("select") => {
                    admin_state.current_focus = AdminFocus::InsideTablesList;
                    let current_profile_idx = admin_state
                        .selected_profile_index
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
                    if admin_state.current_focus == AdminFocus::InsideTablesList
                        && !admin_state.table_list_state.selected().is_none()
                    {
                        *command_message =
                            "Navigating tables. Use Up/Down. Esc to exit.".to_string();
                    } else if admin_state.table_list_state.selected().is_none() {
                        if current_profile_idx.is_none() {
                            *command_message = "No profile selected to view tables.".to_string();
                        } else {
                            *command_message = "No tables in selected profile.".to_string();
                        }
                        admin_state.current_focus = AdminFocus::Tables;
                    }
                    handled = true;
                }
                Some("previous_option") | Some("move_up") => {
                    admin_state.current_focus = AdminFocus::ProfilesPane;
                    *command_message = "Focus: Profiles Pane".to_string();
                    handled = true;
                }
                Some("next_option") | Some("move_down") => {
                    admin_state.current_focus = AdminFocus::Button1;
                    *command_message = "Focus: Add Logic Button".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }

        AdminFocus::InsideTablesList => {
            let Page::Admin(admin_state) = &mut router.current else {
                return false;
            };

            match action.as_deref() {
                Some("move_up") => {
                    let current_profile_idx = admin_state
                        .selected_profile_index
                        .or_else(|| admin_state.profile_list_state.selected());
                    if let Some(p_idx) = current_profile_idx {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            if !profile.tables.is_empty() {
                                list_select_previous(
                                    &mut admin_state.table_list_state,
                                    profile.tables.len(),
                                );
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
                Some("move_down") => {
                    let current_profile_idx = admin_state
                        .selected_profile_index
                        .or_else(|| admin_state.profile_list_state.selected());
                    if let Some(p_idx) = current_profile_idx {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            if !profile.tables.is_empty() {
                                list_select_next(
                                    &mut admin_state.table_list_state,
                                    profile.tables.len(),
                                );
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
                    let table_name = admin_state
                        .selected_profile_index
                        .and_then(|p_idx| app_state.profile_tree.profiles.get(p_idx))
                        .and_then(|p| {
                            admin_state
                                .selected_table_index
                                .and_then(|t_idx| p.tables.get(t_idx))
                        })
                        .map_or("N/A", |t| t.name.as_str());
                    *command_message = format!("Table '{}' set as active.", table_name);
                    handled = true;
                }
                Some("exit_table_scroll") => {
                    admin_state.current_focus = AdminFocus::Tables;
                    *command_message = "Focus: Tables Pane".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }

        AdminFocus::Button1 => {
            // Add Logic Button
            match action.as_deref() {
                Some("select") => {
                    // Extract needed data first, before any router reassignment
                    let (selected_profile_idx, selected_table_idx) =
                        if let Page::Admin(admin_state) = &router.current {
                            (
                                admin_state.selected_profile_index,
                                admin_state.selected_table_index,
                            )
                        } else {
                            return false;
                        };

                    if let Some(p_idx) = selected_profile_idx {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            if let Some(t_idx) = selected_table_idx {
                                if let Some(table) = profile.tables.get(t_idx) {
                                    // Create AddLogic page with selected profile & table
                                    let add_logic_form = AddLogicFormState::new_with_table(
                                        &config.editor,
                                        profile.name.clone(),
                                        Some(table.id),
                                        table.name.clone(),
                                    );

                                    // Store table info for later fetching
                                    app_state.pending_table_structure_fetch =
                                        Some((profile.name.clone(), table.name.clone()));

                                    // Now it's safe to reassign router.current
                                    router.current = Page::AddLogic(add_logic_form);
                                    buffer_state.update_history(AppView::AddLogic);

                                    *command_message = format!(
                                        "Opening Add Logic for table '{}' in profile '{}'...",
                                        table.name, profile.name
                                    );
                                } else {
                                    *command_message =
                                        "Error: Selected table data not found.".to_string();
                                }
                            } else {
                                *command_message = "Select a table first!".to_string();
                            }
                        } else {
                            *command_message =
                                "Error: Selected profile data not found.".to_string();
                        }
                    } else {
                        *command_message = "Select a profile first!".to_string();
                    }
                    handled = true;
                }
                Some("previous_option") | Some("move_up") => {
                    let Page::Admin(admin_state) = &mut router.current else {
                        return false;
                    };
                    admin_state.current_focus = AdminFocus::Tables;
                    *command_message = "Focus: Tables Pane".to_string();
                    handled = true;
                }
                Some("next_option") | Some("move_down") => {
                    let Page::Admin(admin_state) = &mut router.current else {
                        return false;
                    };
                    admin_state.current_focus = AdminFocus::Button2;
                    *command_message = "Focus: Add Table Button".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }

        AdminFocus::Button2 => {
            // Add Table Button - Navigate to AddTable2 (new page)
            match action.as_deref() {
                Some("select") => {
                    let selected_profile_idx = if let Page::Admin(admin_state) = &router.current {
                        admin_state.selected_profile_index
                    } else {
                        return false;
                    };

                    if let Some(p_idx) = selected_profile_idx {
                        if let Some(profile) = app_state.profile_tree.profiles.get(p_idx) {
                            let selected_profile_name = profile.name.clone();

                            // Create AddTable2 page (simple page without canvas)
                            use crate::pages::admin_panel::add_table2::state::AddTable2State;
                            let page = AddTable2State::new(selected_profile_name.clone());

                            // Now safe to reassign router.current
                            router.current = Page::AddTable2(page);
                            buffer_state.update_history(AppView::AddTable2);

                            *command_message = format!(
                                "Opening Add Table 2 for profile '{}'...",
                                selected_profile_name
                            );
                            handled = true;
                        } else {
                            *command_message =
                                "Error: Selected profile index out of bounds.".to_string();
                            handled = true;
                        }
                    } else {
                        *command_message =
                            "Please select a profile ([*]) first to add a table.".to_string();
                        handled = true;
                    }
                }
                Some("previous_option") | Some("move_up") => {
                    let Page::Admin(admin_state) = &mut router.current else {
                        return false;
                    };
                    admin_state.current_focus = AdminFocus::Button1;
                    *command_message = "Focus: Add Logic Button".to_string();
                    handled = true;
                }
                Some("next_option") | Some("move_down") => {
                    let Page::Admin(admin_state) = &mut router.current else {
                        return false;
                    };
                    admin_state.current_focus = AdminFocus::Button3;
                    *command_message = "Focus: Cancel Button".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }

        AdminFocus::Button3 => {
            // Cancel Button - Return to Intro
            match action.as_deref() {
                Some("select") => {
                    router.current = Page::Intro(crate::pages::intro::IntroState::default());
                    buffer_state.update_history(AppView::Intro);
                    *command_message = "Returning to Intro...".to_string();
                    handled = true;
                }
                Some("previous_option") | Some("move_up") => {
                    let Page::Admin(admin_state) = &mut router.current else {
                        return false;
                    };
                    admin_state.current_focus = AdminFocus::Button2;
                    *command_message = "Focus: Add Table Button".to_string();
                    handled = true;
                }
                Some("next_option") | Some("move_down") => {
                    *command_message = "At last focusable button.".to_string();
                    handled = true;
                }
                _ => handled = false,
            }
        }
    }
    handled
}
