// src/modes/handlers/mode_manager.rs

use crate::focus_manager::{FocusManager, FocusTarget};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    General,
    Command,
}

impl AppMode {
    /// Derive mode from FocusManager (single source of truth)
    pub fn from_focus(focus_manager: &FocusManager) -> Self {
        match focus_manager.current() {
            Some(FocusTarget::CommandBar) => AppMode::Command,
            _ => AppMode::General,
        }
    }
}
