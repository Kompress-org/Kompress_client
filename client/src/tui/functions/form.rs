// src/tui/functions/form.rs
use crate::state::pages::canvas_state::CanvasState; // Import the trait
use crate::state::pages::form::FormState;
use crate::services::grpc_client::GrpcClient;
use anyhow::{anyhow, Result};

pub async fn handle_action(
    action: &str,
    form_state: &mut FormState,
    _grpc_client: &mut GrpcClient,
    ideal_cursor_column: &mut usize,
) -> Result<String> {
    // FIX: Call has_unsaved_changes() via the CanvasState trait.
    if form_state.has_unsaved_changes() {
        return Ok(
            "Unsaved changes. Save (Ctrl+S) or Revert (Ctrl+R) before navigating."
                .to_string(),
        );
    }

    let total_count = form_state.total_count;

    match action {
        "previous_entry" => {
            if total_count > 0 {
                if form_state.current_position > 1 {
                    form_state.current_position -= 1;
                } else {
                    form_state.current_position = total_count;
                }
                *ideal_cursor_column = 0;
            }
        }
        "next_entry" => {
            if total_count > 0 {
                if form_state.current_position < total_count {
                    form_state.current_position += 1;
                } else {
                    form_state.current_position = 1;
                }
                *ideal_cursor_column = 0;
            }
        }
        _ => return Err(anyhow!("Unknown form action: {}", action)),
    }

    Ok(String::new())
}
