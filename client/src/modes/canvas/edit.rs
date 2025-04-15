// src/modes/canvas/edit.rs
use crate::config::binds::config::Config;
use crate::services::grpc_client::GrpcClient;
use crate::state::pages::{auth::{LoginState, RegisterState}, canvas_state::CanvasState};
use crate::state::pages::form::FormState;
use crate::modes::handlers::event::EventOutcome;
use crate::functions::modes::edit::{auth_e, form_e};
use crate::state::app::state::AppState;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
// Removed duplicate/unused imports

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
    ideal_cursor_column: &mut usize,
    // command_message: &mut String, // Removed as messages are returned
    current_position: &mut u64,
    total_count: u64,
    grpc_client: &mut GrpcClient,
    app_state: &AppState,
) -> Result<EditEventOutcome, Box<dyn std::error::Error>> {

    // Global command mode check
    if let Some("enter_command_mode") = config.get_action_for_key_in_mode(
        &config.keybindings.global,
        key.code,
        key.modifiers
    ) {
        return Ok(EditEventOutcome::Message("Switching to Command Mode...".to_string()));
    }

    // Common actions (save/revert)
    if let Some(action) = config.get_action_for_key_in_mode(
        &config.keybindings.common,
        key.code,
        key.modifiers
    ) {
        if matches!(action, "save" | "revert") {
            // Ensure all branches result in Result<String, Error> before the final Ok(...) wrap
            let message_string: String = if app_state.ui.show_login {
                auth_e::execute_common_action(
                    action,
                    login_state,
                    grpc_client,
                    current_position,
                    total_count
                ).await? // Results in String on success
            } else if app_state.ui.show_register {
                auth_e::execute_common_action(
                    action,
                    register_state,
                    grpc_client,
                    current_position,
                    total_count
                ).await? // Results in String on success
            } else {
                let outcome = form_e::execute_common_action(
                    action,
                    form_state,
                    grpc_client,
                    current_position,
                    total_count
                ).await?; // This returns EventOutcome on success

                // Extract the message string from the EventOutcome
                match outcome {
                    EventOutcome::Ok(msg) => msg,
                    EventOutcome::DataSaved(_, msg) => msg,
                    _ => format!("Unexpected outcome from common action: {:?}", outcome),
                }
            };
            // Wrap the resulting String message
            return Ok(EditEventOutcome::Message(message_string));
        }
    }

    // Edit-specific actions
    if let Some(action) = config.get_edit_action_for_key(key.code, key.modifiers) {
        if action == "exit" {
            if app_state.ui.show_register && register_state.in_suggestion_mode {
                // Call the action, get Result<String, Error>
                let msg = auth_e::execute_edit_action(
                    "exit_suggestion_mode",
                    key,
                    register_state,
                    ideal_cursor_column,
                    grpc_client,
                    current_position,
                    total_count,
                ).await?; // Results in String on success
                // Wrap the String message
                return Ok(EditEventOutcome::Message(msg));
            } else {
                // Signal exit
                return Ok(EditEventOutcome::ExitEditMode);
            }
        }

        // Special handling for role field suggestions
        if app_state.ui.show_register && register_state.current_field() == 4 {
            if !register_state.in_suggestion_mode && key.code == KeyCode::Tab && key.modifiers == KeyModifiers::NONE {
                register_state.update_role_suggestions();
                if !register_state.role_suggestions.is_empty() {
                    register_state.in_suggestion_mode = true;
                    register_state.selected_suggestion_index = Some(0);
                    return Ok(EditEventOutcome::Message("Suggestions shown".to_string()));
                } else { // Added else here for clarity
                    return Ok(EditEventOutcome::Message("No suggestions available".to_string()));
                }
            }
        }

        // Execute other edit actions
        let msg = if app_state.ui.show_login {
            auth_e::execute_edit_action(
                action,
                key,
                login_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count
            ).await? // Results in String
        } else if app_state.ui.show_register {
            auth_e::execute_edit_action(
                action,
                key,
                register_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count
            ).await? // Results in String
        } else {
            form_e::execute_edit_action(
                action,
                key,
                form_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count
            ).await? // Results in String
        };
        // Wrap the resulting String message
        return Ok(EditEventOutcome::Message(msg));
    }

    // Character insertion
    if let KeyCode::Char(_) = key.code {
        if app_state.ui.show_register && register_state.in_suggestion_mode {
            register_state.in_suggestion_mode = false;
            register_state.show_role_suggestions = false;
            register_state.selected_suggestion_index = None;
        }

        // Execute insert_char action
        let msg = if app_state.ui.show_login {
            auth_e::execute_edit_action(
                "insert_char",
                key,
                login_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count
            ).await? // Results in String
        } else if app_state.ui.show_register {
            auth_e::execute_edit_action(
                "insert_char",
                key,
                register_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count
            ).await? // Results in String
        } else {
            form_e::execute_edit_action(
                "insert_char",
                key,
                form_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count
            ).await? // Results in String
        };
        // Wrap the resulting String message
        return Ok(EditEventOutcome::Message(msg));
    }

    // Handle Backspace/Delete
    if matches!(key.code, KeyCode::Backspace | KeyCode::Delete) {
        if app_state.ui.show_register && register_state.in_suggestion_mode {
            register_state.in_suggestion_mode = false;
            register_state.show_role_suggestions = false;
            register_state.selected_suggestion_index = None;
        }

        let action_str = if key.code == KeyCode::Backspace { "backspace" } else { "delete_char" };
        // Ensure both branches result in a String *before* wrapping
        let result_msg: String = if app_state.ui.show_register {
             auth_e::execute_edit_action(
                action_str,
                key,
                register_state,
                ideal_cursor_column,
                grpc_client,
                current_position,
                total_count
            ).await? // Results in String
        } else {
             // Return String directly, not Ok(String)
             "Action not applicable here".to_string()
        }; // Semicolon here ends the if/else expression

        // Wrap the resulting String message
        return Ok(EditEventOutcome::Message(result_msg));
    }

    // Default return if no other handler matched
    Ok(EditEventOutcome::Message("".to_string()))
}

