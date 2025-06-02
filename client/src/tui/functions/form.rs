// src/tui/functions/form.rs
use crate::state::pages::form::FormState;
use crate::services::grpc_client::GrpcClient;
use crate::state::pages::canvas_state::CanvasState;
use crate::services::ui_service::UiService;
use anyhow::{anyhow, Result};

pub async fn handle_action(
    action: &str,
    form_state: &mut FormState,
    grpc_client: &mut GrpcClient,
    current_position: &mut u64,
    total_count: u64,
    ideal_cursor_column: &mut usize,
) -> Result<String> {
    // Check for unsaved changes in both cases
    if form_state.has_unsaved_changes() {
        return Ok(
            "Unsaved changes. Save (Ctrl+S) or Revert (Ctrl+R) before navigating."
                .to_string(),
        );
    }

    match action {
        "previous_entry" => {
            let new_position = form_state.current_position.saturating_sub(1);
            if new_position >= 1 {
                form_state.current_position = new_position;
                *current_position = new_position;
                
                if new_position <= form_state.total_count {
                    let load_message = UiService::load_table_data_by_position(grpc_client, form_state).await?;
                    
                    let current_input = form_state.get_current_input();
                    let max_cursor_pos = if !current_input.is_empty() {
                        current_input.len() - 1
                    } else { 0 };
                    form_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
                    
                    Ok(load_message)
                } else {
                    Ok(format!("Moved to position {}", new_position))
                }
            } else {
                Ok("Already at first position".into())
            }
        }
        "next_entry" => {
            if form_state.current_position <= form_state.total_count {
                form_state.current_position += 1;
                *current_position = form_state.current_position;
                
                if form_state.current_position <= form_state.total_count {
                    let load_message = UiService::load_table_data_by_position(grpc_client, form_state).await?;
                    
                    let current_input = form_state.get_current_input();
                    let max_cursor_pos = if !current_input.is_empty() {
                        current_input.len() - 1
                    } else { 0 };
                    form_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
                    
                    Ok(load_message)
                } else {
                    form_state.reset_to_empty();
                    form_state.current_field = 0;
                    form_state.current_cursor_pos = 0;
                    *ideal_cursor_column = 0;
                    Ok("New form entry mode".into())
                }
            } else {
                Ok("Already at last entry".into())
            }
        }
        _ => Err(anyhow!("Unknown form action: {}", action))
    }
}
