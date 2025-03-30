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
                // From Return button to last field (password)
                auth_state.return_selected = false;
                auth_state.current_field = 1;
            } else if auth_state.current_field == 1 {
                // Password -> Username
                auth_state.current_field = 0;
            } else if auth_state.current_field == 0 {
                // Username -> Password (wrap around fields only)
                auth_state.current_field = 1;
            } else if auth_state.current_field == 2 {
                // From Login button to Password field
                auth_state.current_field = 1;
            }

            // Update cursor position only when in a field
            if auth_state.current_field < 2 {
                let current_input = auth_state.get_current_input();
                let max_cursor_pos = current_input.len();
                auth_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
            }

            Ok(format!("Navigation 'up' from functions/login"))
        }
        "move_down" => {
            if auth_state.return_selected {
                // From Return button to first field (username)
                auth_state.return_selected = false;
                auth_state.current_field = 0;
            } else if auth_state.current_field == 0 {
                // Username -> Password
                auth_state.current_field = 1;
            } else if auth_state.current_field == 1 {
                // Password -> Login button
                auth_state.current_field = 2;
                auth_state.return_selected = false;
            } else if auth_state.current_field == 2 {
                // Login button -> Return button
                auth_state.return_selected = true;
            }

            // Update cursor position only when in a field
            if auth_state.current_field < 2 {
                let current_input = auth_state.get_current_input();
                let max_cursor_pos = current_input.len();
                auth_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
            }

            Ok(format!("Navigation 'down' from functions/login"))
        }
        _ => Err("Unknown login action".into())
    }
}
