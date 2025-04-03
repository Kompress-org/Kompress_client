// src/modes/canvas/edit.rs

use crate::config::binds::config::Config;
use crate::services::grpc_client::GrpcClient;
use crate::state::canvas_state::CanvasState;
use crate::state::pages::form::FormState;
use crate::functions::modes::edit::form_e;
use crossterm::event::{KeyCode, KeyEvent};
use std::any::Any;

pub async fn handle_edit_event_internal<S: CanvasState + Any>(
    key: KeyEvent,
    config: &Config,
    state: &mut S,
    ideal_cursor_column: &mut usize,
    command_message: &mut String,
    is_saved: &mut bool,
    current_position: &mut u64,
    total_count: u64,
    grpc_client: &mut GrpcClient,
) -> Result<String, Box<dyn std::error::Error>> {
    if let Some(action) = config.get_action_for_key_in_mode(
        &config.keybindings.global,
        key.code,
        key.modifiers,
    ) {
        if action == "enter_command_mode" {
            *command_message = "Switching to Command Mode...".to_string();
            return Ok(command_message.clone());
        }
    }

    if let Some(action) = config.get_action_for_key_in_mode(
        &config.keybindings.common,
        key.code,
        key.modifiers,
    ) {
        if action == "save" || action == "revert" {
            return form_e::execute_common_action(
                action,
                state,
                grpc_client,
                is_saved,
                current_position,
                total_count,
            )
            .await;
        }
    }

    if let Some(action) = config.get_edit_action_for_key(key.code, key.modifiers) {
        return form_e::execute_edit_action(
            action,
            key,
            state,
            ideal_cursor_column,
            grpc_client,
            is_saved,
            current_position,
            total_count,
        )
        .await;
    }

    if let KeyCode::Char(c) = key.code {
        return form_e::execute_edit_action(
            "insert_char",
            key,
            state,
            ideal_cursor_column,
            grpc_client,
            is_saved,
            current_position,
            total_count,
        )
        .await;
    }

    Ok(command_message.clone())
}
