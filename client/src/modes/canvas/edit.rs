// src/modes/canvas/edit.rs
use crate::config::binds::config::Config;
use crate::services::grpc_client::GrpcClient;
use crate::state::pages::{
    auth::{LoginState, RegisterState},
    canvas_state::CanvasState,
};
use crate::state::pages::form::FormState;
use crate::state::pages::add_table::AddTableState; // Added
use crate::modes::handlers::event::EventOutcome;
use crate::functions::modes::edit::{auth_e, form_e};
use crate::functions::modes::edit::add_table_e; // Added
use crate::state::app::state::AppState;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditEventOutcome {
    Message(String), // Return a message, stay in Edit mode
    ExitEditMode,    // Signal to exit Edit mode
}

pub async fn handle_edit_event(
    key: KeyEvent,
    config: &Config,
    form_state: &mut FormState,
    login_state: &mut LoginState,
    register_state: &mut RegisterState,
    add_table_state: &mut AddTableState, // Added
    ideal_cursor_column: &mut usize,
    current_position: &mut u64,
    total_count: u64,
    grpc_client: &mut GrpcClient,
    app_state: &AppState,
) -> Result<EditEventOutcome, Box<dyn std::error::Error>> {
    // Global command mode check (should ideally be handled before calling this function)
    if let Some("enter_command_mode") = config.get_action_for_key_in_mode(
        &config.keybindings.global,
        key.code,
        key.modifiers,
    ) {
        // This mode change should likely be handled in event.rs
        // Returning a message here might prevent the mode switch.
        // Consider if this check is necessary here.
        return Ok(EditEventOutcome::Message(
            "Command mode entry handled globally.".to_string(),
        ));
    }

    if let Some(action) = config.get_action_for_key_in_mode(
        &config.keybindings.common,
        key.code,
        key.modifiers,
    ).as_deref() {
        if matches!(action, "save" | "revert") {
            let message_string: String = if app_state.ui.show_login {
                auth_e::execute_common_action(
                    action,
                    login_state,
                    grpc_client,
                    current_position,
                    total_count,
                )
                .await?
            } else if app_state.ui.show_register {
                // Keeping this block as requested
                auth_e::execute_common_action(
                    action,
                    register_state,
                    grpc_client,
                    current_position,
                    total_count,
                )
                .await? // Results in String on success
            } else if app_state.ui.show_add_table {
                // Placeholder - common actions for AddTable might be different
                format!(
                    "Action '{}' not fully implemented for Add Table view here.",
                    action
                )
            } else { // Assuming FormState otherwise
                let outcome = form_e::execute_common_action(
                    action,
                    form_state,
                    grpc_client,
                    current_position,
                    total_count,
                )
                .await?;
                match outcome {
                    EventOutcome::Ok(msg) => msg,
                    EventOutcome::DataSaved(_, msg) => msg,
                    _ => format!(
                        "Unexpected outcome from common action: {:?}",
                        outcome
                    ),
                }
            };
            return Ok(EditEventOutcome::Message(message_string));
        }
    }

    // Edit-specific actions
    if let Some(action) =
        config.get_edit_action_for_key(key.code, key.modifiers)
            .as_deref() {
        if action == "exit_edit_mode" {
            // Handle exiting suggestion mode in Register view first
            if app_state.ui.show_register && register_state.in_suggestion_mode {
                let msg = auth_e::execute_edit_action(
                    "exit_suggestion_mode", // Specific action for suggestion exit
                    key,
                    register_state,
                    ideal_cursor_column,
                    grpc_client, // Pass necessary args if needed by auth_e
                    current_position,
                    total_count,
                )
                .await?;
                return Ok(EditEventOutcome::Message(msg));
            } else {
                // Signal exit from Edit mode
                return Ok(EditEventOutcome::ExitEditMode);
            }
        }

        // Special handling for role field suggestions (Register view only)
        if app_state.ui.show_register && register_state.current_field() == 4 {
            // Check if Tab was pressed to *enter* suggestion mode
            if !register_state.in_suggestion_mode
                && key.code == KeyCode::Tab
                && key.modifiers == KeyModifiers::NONE
            {
                register_state.update_role_suggestions();
                if !register_state.role_suggestions.is_empty() {
                    register_state.in_suggestion_mode = true;
                    register_state.selected_suggestion_index = Some(0); // Select first suggestion
                    return Ok(EditEventOutcome::Message(
                        "Suggestions shown".to_string(),
                    ));
                } else {
                    return Ok(EditEventOutcome::Message(
                        "No suggestions available".to_string(),
                    ));
                }
            }
            // Handle suggestion navigation/selection if already in suggestion mode
            if register_state.in_suggestion_mode
                && matches!(
                    action,
                    "suggestion_down"
                        | "suggestion_up"
                        | "select_suggestion"
                )
            {
                let msg = auth_e::execute_edit_action(
                    action, // Pass the specific suggestion action
                    key,
                    register_state,
                    ideal_cursor_column,
                    grpc_client,
                    current_position,
                    total_count,
                )
                .await?;
                return Ok(EditEventOutcome::Message(msg));
            }
        }

        // Execute other edit actions based on the current view
        let msg = if app_state.ui.show_login {
            auth_e::execute_edit_action(
                action,
                key,
                login_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count,
            )
            .await?
        } else if app_state.ui.show_add_table {
            add_table_e::execute_edit_action(
                action,
                key,
                add_table_state,
                ideal_cursor_column,
                // Pass other necessary params if add_table_e needs them
            )
            .await?
        } else if app_state.ui.show_register {
            auth_e::execute_edit_action(
                action,
                key,
                register_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count,
            )
            .await?
        } else {
            // Assuming FormState otherwise
            form_e::execute_edit_action(
                action,
                key,
                form_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count,
            )
            .await?
        };
        return Ok(EditEventOutcome::Message(msg));
    }

    // --- Character insertion ---
    if let KeyCode::Char(c) = key.code {
        // Exit suggestion mode in Register view if a character is typed
        if app_state.ui.show_register && register_state.in_suggestion_mode {
            register_state.in_suggestion_mode = false;
            register_state.show_role_suggestions = false;
            register_state.selected_suggestion_index = None;
        }

        // Execute insert_char action based on the current view
        let msg = if app_state.ui.show_login {
            auth_e::execute_edit_action(
                "insert_char",
                key, // Pass the key event containing the char
                login_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count,
            )
            .await?
        } else if app_state.ui.show_add_table {
            add_table_e::execute_edit_action(
                "insert_char",
                key,
                add_table_state,
                ideal_cursor_column,
            )
            .await?
        } else if app_state.ui.show_register {
            auth_e::execute_edit_action(
                "insert_char",
                key,
                register_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count,
            )
            .await?
        } else {
            // Assuming FormState otherwise
            form_e::execute_edit_action(
                "insert_char",
                key,
                form_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count,
            )
            .await?
        };
        // Update role suggestions after insertion if needed (Register view)
        if app_state.ui.show_register && register_state.current_field() == 4 {
             register_state.update_role_suggestions();
        }

        return Ok(EditEventOutcome::Message(msg));
    }

    // --- Handle Backspace/Delete ---
    if matches!(key.code, KeyCode::Backspace | KeyCode::Delete) {
        // Exit suggestion mode in Register view
        if app_state.ui.show_register && register_state.in_suggestion_mode {
            register_state.in_suggestion_mode = false;
            register_state.show_role_suggestions = false;
            register_state.selected_suggestion_index = None;
        }

        let action_str = if key.code == KeyCode::Backspace {
            "delete_char_backward"
        } else {
            "delete_char_forward"
        };

        // Execute delete action based on the current view
        let result_msg: String = if app_state.ui.show_login {
            auth_e::execute_edit_action(
                action_str,
                key,
                login_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count,
            )
            .await?
        } else if app_state.ui.show_add_table {
            add_table_e::execute_edit_action(
                action_str,
                key,
                add_table_state,
                ideal_cursor_column,
            )
            .await?
        } else if app_state.ui.show_register {
            auth_e::execute_edit_action(
                action_str,
                key,
                register_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count,
            )
            .await?
        } else {
            // Assuming FormState otherwise
             form_e::execute_edit_action(
                action_str,
                key,
                form_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count
            ).await?
        };
         // Update role suggestions after deletion if needed (Register view)
        if app_state.ui.show_register && register_state.current_field() == 4 {
             register_state.update_role_suggestions();
        }

        return Ok(EditEventOutcome::Message(result_msg));
    }

    // Default return if no other handler matched
    Ok(EditEventOutcome::Message("".to_string()))
}

