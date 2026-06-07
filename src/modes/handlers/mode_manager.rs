// src/modes/handlers/mode_manager.rs

use crate::focus_manager::{FocusManagerExt, FocusTarget, OverlayKind, OverlayPayload};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    General,
    Command,
}

impl AppMode {
    /// Derive mode from FocusManager (single source of truth)
    pub fn from_focus(
        focus_manager: &tui_pages::FocusManager<OverlayKind, OverlayPayload>,
    ) -> Self {
        match focus_manager.current_target() {
            Some(FocusTarget::CommandBar) => AppMode::Command,
            _ => AppMode::General,
        }
    }
}
