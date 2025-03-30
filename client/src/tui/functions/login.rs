// src/tui/functions/login.rs
use crate::state::pages::auth::AuthState;
use crate::state::canvas_state::CanvasState;

pub async fn handle_action(
    action: &str,
    auth_state: &mut AuthState,
    ideal_cursor_column: &mut usize,
) -> Result<String, Box<dyn std::error::Error>> {
    match action {
        "move_up" => {
            if auth_state.return_selected {
                // Coming from return button to fields
                auth_state.return_selected = false;
                auth_state.current_field = 1; // Focus on password field
            } else if auth_state.current_field == 1 {
                // Moving from password to username/email
                auth_state.current_field = 0;
            } else if auth_state.current_field == 0 {
                // Wrap around to buttons
                auth_state.return_selected = false; // Select Login button
            }

            // Update cursor position when in a field
            if !auth_state.return_selected {
                let current_input = auth_state.get_current_input();
                let max_cursor_pos = current_input.len();
                auth_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
            }

            Ok(format!("Navigation 'up' from functions/login"))
        },
        "move_down" => {
            if auth_state.return_selected {
                // Coming from return button to fields
                auth_state.return_selected = false;
                auth_state.current_field = 0; // Focus on username field
            } else if auth_state.current_field == 0 {
                // Moving from username/email to password
                auth_state.current_field = 1;
            } else if auth_state.current_field == 1 {
                // Moving from password to buttons
                auth_state.return_selected = false; // Select Login button
            }

            // Update cursor position when in a field
            if !auth_state.return_selected {
                let current_input = auth_state.get_current_input();
                let max_cursor_pos = current_input.len();
                auth_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
            }

            Ok(format!("Navigation 'down' from functions/login"))
        },
        _ => Err("Unknown login action".into())
    }
}

