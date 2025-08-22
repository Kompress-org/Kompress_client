// src/modes/handlers/mode_manager.rs
use crate::state::app::state::AppState;
use crate::modes::handlers::event::EventHandler;
use crate::state::pages::add_logic::AddLogicFocus;
use crate::pages::routing::{Router, Page};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    General,   // For intro and admin screens
    ReadOnly,  // Canvas read-only mode
    Edit,      // Canvas edit mode
    Highlight, // Canvas highlight/visual mode
    Command,   // Command mode overlay
}

impl From<canvas::AppMode> for AppMode {
    fn from(mode: canvas::AppMode) -> Self {
        match mode {
            canvas::AppMode::General => AppMode::General,
            canvas::AppMode::ReadOnly => AppMode::ReadOnly,
            canvas::AppMode::Edit => AppMode::Edit,
            canvas::AppMode::Highlight => AppMode::Highlight,
            canvas::AppMode::Command => AppMode::Command,
        }
    }
}

pub struct ModeManager;

impl ModeManager {
    /// Determine current mode based on app state + router
    pub fn derive_mode(
        app_state: &AppState,
        event_handler: &EventHandler,
        router: &Router,
    ) -> AppMode {
        // Navigation palette always forces General
        if event_handler.navigation_state.active {
            return AppMode::General;
        }

        // Explicit command mode flag
        if event_handler.command_mode {
            return AppMode::Command;
        }

        match &router.current {
            // --- Form view ---
            Page::Form(_) if !app_state.ui.focus_outside_canvas => {
                if let Some(editor) = &app_state.form_editor {
                    return AppMode::from(editor.mode());
                }
                AppMode::General
            }

            // --- AddLogic view ---
            Page::AddLogic(state) => match state.current_focus {
                AddLogicFocus::InputLogicName
                | AddLogicFocus::InputTargetColumn
                | AddLogicFocus::InputDescription => {
                    if event_handler.is_edit_mode {
                        AppMode::Edit
                    } else {
                        AppMode::ReadOnly
                    }
                }
                _ => AppMode::General,
            },

            // --- AddTable view ---
            Page::AddTable(_) => {
                if app_state.ui.focus_outside_canvas {
                    AppMode::General
                } else if event_handler.is_edit_mode {
                    AppMode::Edit
                } else {
                    AppMode::ReadOnly
                }
            }

            // --- Login/Register views ---
            Page::Login(_) | Page::Register(_) => {
                if event_handler.is_edit_mode {
                    AppMode::Edit
                } else {
                    AppMode::ReadOnly
                }
            }

            // --- Everything else (Intro, Admin, etc.) ---
            _ => AppMode::General,
        }
    }

    // Mode transition rules
    pub fn can_enter_command_mode(current_mode: AppMode) -> bool {
        !matches!(current_mode, AppMode::Edit)
    }

    pub fn can_enter_edit_mode(current_mode: AppMode) -> bool {
        matches!(current_mode, AppMode::ReadOnly)
    }

    pub fn can_enter_read_only_mode(current_mode: AppMode) -> bool {
        matches!(
            current_mode,
            AppMode::Edit | AppMode::Command | AppMode::Highlight
        )
    }

    pub fn can_enter_highlight_mode(current_mode: AppMode) -> bool {
        matches!(current_mode, AppMode::ReadOnly)
    }
}
