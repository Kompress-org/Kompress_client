// src/state/pages/auth.rs
use crate::state::canvas_state::CanvasState;

#[derive(Default)]
pub struct AuthState {
    pub return_selected: bool,
    pub username: String,
    pub password: String,
    pub error_message: Option<String>,
    pub current_field: usize,
    pub current_cursor_pos: usize,
    pub auth_token: Option<String>,
    pub user_id: Option<String>,
    pub role: Option<String>,
}

impl AuthState {
    pub fn new() -> Self {
        Self {
            return_selected: false,
            username: String::new(),
            password: String::new(),
            error_message: None,
            current_field: 0,
            current_cursor_pos: 0,
            auth_token: None,
            user_id: None,
            role: None,
        }
    }
}

impl CanvasState for AuthState {
    fn current_field(&self) -> usize {
        self.current_field
    }

    fn current_cursor_pos(&self) -> usize {
        self.current_cursor_pos
    }

    fn has_unsaved_changes(&self) -> bool {
        // Auth form doesn't need unsaved changes tracking
        false
    }

    fn inputs(&self) -> Vec<&String> {
        vec![&self.username, &self.password]
    }

    fn get_current_input(&self) -> &str {
        match self.current_field {
            0 => &self.username,
            1 => &self.password,
            _ => "", // Return empty string for invalid index instead of panicking
        }
    }

    fn get_current_input_mut(&mut self) -> &mut String {
        match self.current_field {
            0 => &mut self.username,
            1 => &mut self.password,
            _ => panic!("Invalid current_field index in AuthState"),
        }
    }

    fn fields(&self) -> Vec<&str> {
        vec!["Username/Email", "Password"]
    }

    // --- Implement the setter methods ---
    fn set_current_field(&mut self, index: usize) {
        // AuthState only has 2 fields (0 and 1)
        if index < 2 {
            self.current_field = index;
        }
    }

    fn set_current_cursor_pos(&mut self, pos: usize) {
        // Optional: Add validation based on current input length if needed
        self.current_cursor_pos = pos;
    }

    fn set_has_unsaved_changes(&mut self, _changed: bool) {
        // Auth form doesn't track unsaved changes, so do nothing
    }
}
