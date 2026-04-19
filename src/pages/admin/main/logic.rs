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
        AdminFocus::InsideTablesList => match action.as_ref() {
            "select" => {
                if admin_state.selected_profile_index.is_none() {
                    AdminOutcome::ShowTableNeedsProfileDialog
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
            if let Page::Admin(admin_state) = &mut router.current {
                admin_state.selected_profile_index = admin_state.profile_list_state.selected();
            }
            app_state.selected_profile = Some(profile_name.clone());
            *command_message = format!("Profile '{}' selected.", profile_name);
        }
        AdminOutcome::TableSelected {
            profile_name,
            table_name,
        } => {
            if let Page::Admin(admin_state) = &mut router.current {
                admin_state.selected_table_index = admin_state.table_list_state.selected();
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
        AdminOutcome::ShowTableNeedsProfileDialog => {
            // This is now handled in handle_movement which returns AppAction::ShowDialog directly
            // This case is kept for exhaustiveness
        }
        AdminOutcome::None => {}
    }
}
