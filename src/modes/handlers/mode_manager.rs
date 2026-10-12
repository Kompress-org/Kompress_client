// src/modes/handlers/mode_manager.rs

use crate::focus_manager::{Control, FocusManagerExt, FocusTarget, OverlayPayload};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    General,
    Command,
}

impl AppMode {
    /// Derive mode from tui-pages focus.
    pub fn from_focus(focus_manager: &tui_pages::FocusManager<Control, OverlayPayload>) -> Self {
        match focus_manager.current_target() {
            Some(FocusTarget::Overlay(crate::focus_manager::Control::CommandBar)) => {
                AppMode::Command
            }
            _ => AppMode::General,
        }
    }
}
