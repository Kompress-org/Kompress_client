// src/functions/modes/edit/form_e.rs

use crate::modes::handlers::event::EventOutcome;
use crate::services::grpc_client::GrpcClient;
use crate::state::pages::canvas_state::CanvasState;
use crate::state::pages::form::FormState;
use crate::tui::functions::common::form;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};

pub async fn execute_common_action(
    action: &str,
    state: &mut FormState,
    grpc_client: &mut GrpcClient,
) -> Result<EventOutcome> {
    match action {
        "save" => {
            let outcome = form::save(state, grpc_client).await?;
            let message = match outcome {
                form::SaveOutcome::NoChange => "No changes to save".to_string(),
                form::SaveOutcome::UpdatedExisting => "Entry updated successfully".to_string(),
                form::SaveOutcome::CreatedNew(id) => format!("New entry {} created", id),
            };
            Ok(EventOutcome::DataSaved(outcome, message))
        }
        "revert" => {
            let message = form::revert(state, grpc_client).await?;
            Ok(EventOutcome::Ok(message))
        }
        _ => Ok(EventOutcome::Ok(format!(
            "Unknown common action: {}",
            action
        ))),
    }
}

    pub async fn execute_edit_action(
    action: &str,
    key: KeyEvent,
    state: &mut FormState,
    ideal_cursor_column: &mut usize,
) -> Result<String> {
    // --- Autocomplete Interaction Logic ---
    if state.autocomplete_active {
        match action {
            "suggestion_down" => {
                // ... logic is correct ...
                if !state.autocomplete_suggestions.is_empty() {
                    let current = state.selected_suggestion_index.unwrap_or(0);
                    let next = (current + 1) % state.autocomplete_suggestions.len();
                    state.selected_suggestion_index = Some(next);
                }
                return Ok(String::new());
            }
            "suggestion_up" => {
                // ... logic is correct ...
                if !state.autocomplete_suggestions.is_empty() {
                    let current = state.selected_suggestion_index.unwrap_or(0);
                    let prev = if current == 0 {
                        state.autocomplete_suggestions.len() - 1
                    } else {
                        current - 1
                    };
                    state.selected_suggestion_index = Some(prev);
                }
                return Ok(String::new());
            }

            // --- THIS IS THE FIX ---
            // We only handle "exit" if autocomplete is active.
            "exit" => {
                state.deactivate_autocomplete();
                return Ok("Autocomplete cancelled".to_string());
            }
            // --- END OF FIX ---

            "enter_decider" => {
                // ... logic is correct ...
                if let Some(selected_idx) = state.selected_suggestion_index {
                    if let Some(selection) = state.autocomplete_suggestions.get(selected_idx).cloned() {
                        *state.get_current_input_mut() = selection;
                        state.deactivate_autocomplete();
                        state.set_has_unsaved_changes(true);
                        return Ok("Selection made".to_string());
                    }
                }
            }
            _ => {}
        }
    }

    // --- Default Edit Actions ---
    match action {
        "next_field" => {
            let next_field = (state.current_field() + 1) % state.fields.len();
            state.set_current_field(next_field);
            let len = state.get_current_input().len();
            state.set_current_cursor_pos(len);
            *ideal_cursor_column = len;
            Ok(String::new())
        }
        "prev_field" => {
            let prev_field = if state.current_field() == 0 {
                state.fields().len() - 1
            } else {
                state.current_field() - 1
            };
            state.set_current_field(prev_field);
            let len = state.get_current_input().len();
            state.set_current_cursor_pos(len);
            *ideal_cursor_column = len;
            Ok(String::new())
        }
        "insert_char" => {
            if let KeyCode::Char(c) = key.code {
                let current_pos = state.current_cursor_pos();
                state.get_current_input_mut().insert(current_pos, c);
                state.set_current_cursor_pos(current_pos + 1);
                state.set_has_unsaved_changes(true);
            }
            Ok(String::new())
        }
        "delete_char_backward" => {
            let current_pos = state.current_cursor_pos();
            if current_pos > 0 {
                state.get_current_input_mut().remove(current_pos - 1);
                state.set_current_cursor_pos(current_pos - 1);
                state.set_has_unsaved_changes(true);
            }
            Ok(String::new())
        }
        "delete_char_forward" => {
            let current_pos = state.current_cursor_pos();
            if current_pos < state.get_current_input().len() {
                state.get_current_input_mut().remove(current_pos);
                state.set_has_unsaved_changes(true);
            }
            Ok(String::new())
        }
        "move_left" => {
            let current_pos = state.current_cursor_pos();
            let new_pos = current_pos.saturating_sub(1);
            state.set_current_cursor_pos(new_pos);
            *ideal_cursor_column = new_pos;
            Ok(String::new())
        }
        "move_right" => {
            let current_pos = state.current_cursor_pos();
            let len = state.get_current_input().len();
            if current_pos < len {
                let new_pos = current_pos + 1;
                state.set_current_cursor_pos(new_pos);
                *ideal_cursor_column = new_pos;
            }
            Ok(String::new())
        }
        _ => Ok(format!("Unknown edit action: {}", action)),
    }
}
