// src/client/ui/handlers/state.rs

use std::env;
use common::proto::multieko2::table_definition::ProfileTreeResponse;

pub struct UiState {
    pub show_sidebar: bool,
    pub profile_tree: ProfileTreeResponse,
}

pub struct AppState {
    // Core editor state
    pub is_saved: bool,
    pub current_dir: String,
    pub total_count: u64,
    pub current_position: u64,

    // UI preferences
    pub ui: UiState,
}

impl AppState {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let current_dir = env::current_dir()?
            .to_string_lossy()
            .to_string();
        Ok(AppState {
            is_saved: false,
            current_dir,
            total_count: 0,
            current_position: 0,
            ui: UiState::default(),
        })
    }

    // Existing methods remain unchanged
    pub fn update_total_count(&mut self, total_count: u64) {
        self.total_count = total_count;
    }

    pub fn update_current_position(&mut self, current_position: u64) {
        self.current_position = current_position;
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            show_sidebar: true,
            profile_tree: ProfileTreeResponse::default(),
        }
    }
}
