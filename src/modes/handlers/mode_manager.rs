// src/modes/handlers/mode_manager.rs

use crate::state::app::state::AppState;
use crate::modes::handlers::event::EventHandler;
use crate::pages::{Router, Page};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    /// General mode = when focus is outside any canvas
    /// (Intro, Admin, Login/Register buttons, AddTable/AddLogic menus, dialogs, etc.)
    General,

    /// Command overlay (":" or "ctrl+;"), available globally
    Command,
}

