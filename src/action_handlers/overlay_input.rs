// src/action_handlers/overlay_input.rs
//
// Centralized router for overlay input handling.
// Each overlay can have its own handler module, but routing happens here.

use crate::focus_manager::FocusTarget;
use crate::state::app::state::AppState;
use crate::command_pipeline::resolver::CommandResolver;
use crate::modes::general::command_navigation::NavigationState;
use crossterm::event::KeyCode;

/// Result of handling input - tells executor what to do next
#[derive(Debug, Clone)]
pub enum OverlayInputResult {
    /// Input consumed, continue
    Consumed,
    /// Overlay wants to close
    Close,
    /// Overlay wants to submit/execute something
    Submit(OverlaySubmission),
    /// Input not handled by overlay
    NotHandled,
}

/// What the overlay wants to submit
#[derive(Debug, Clone)]
pub enum OverlaySubmission {
    /// Command bar: execute this command string
    Command(String),
    /// Find file: navigate to this path
    NavigateToPath(String),
    /// Search: search for this query
    Search(String),
}

/// Routes character input to the appropriate overlay handler
pub fn route_char(
    target: &FocusTarget,
    c: char,
    state: &mut AppState,
    command_resolver: &mut CommandResolver,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::CommandBar => {
            state.interaction.command_input.push(c);
            command_resolver.touch();
            OverlayInputResult::Consumed
        }
        FocusTarget::FindFilePalette => {
            navigation_state.type_char(c);
            state.interaction.command_message.clear();
            OverlayInputResult::Consumed
        }
        FocusTarget::SearchPalette => {
            // TODO: implement search typing
            OverlayInputResult::Consumed
        }
        _ => OverlayInputResult::NotHandled,
    }
}

/// Routes backspace to the appropriate overlay handler
pub fn route_backspace(
    target: &FocusTarget,
    state: &mut AppState,
    command_resolver: &mut CommandResolver,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::CommandBar => {
            state.interaction.command_input.pop();
            command_resolver.touch();
            OverlayInputResult::Consumed
        }
        FocusTarget::FindFilePalette => {
            navigation_state.backspace();
            OverlayInputResult::Consumed
        }
        FocusTarget::SearchPalette => {
            // TODO: implement search backspace
            OverlayInputResult::Consumed
        }
        _ => OverlayInputResult::NotHandled,
    }
}

/// Routes Enter/Submit to the appropriate overlay handler
pub fn route_submit(
    target: &FocusTarget,
    state: &mut AppState,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::CommandBar => {
            let cmd = state.interaction.command_input.trim().to_string();
            OverlayInputResult::Submit(OverlaySubmission::Command(cmd))
        }
        FocusTarget::FindFilePalette => {
            if let Some(path) = navigation_state.get_selected_path() {
                OverlayInputResult::Submit(OverlaySubmission::NavigateToPath(path))
            } else {
                OverlayInputResult::Close
            }
        }
        FocusTarget::SearchPalette => {
            // TODO: implement search submit
            OverlayInputResult::Close
        }
        _ => OverlayInputResult::NotHandled,
    }
}

/// Routes navigation (up/down) within overlay
pub fn route_navigation(
    target: &FocusTarget,
    direction: NavigationDirection,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::FindFilePalette => {
            match direction {
                NavigationDirection::Up => navigation_state.select_previous(),
                NavigationDirection::Down => navigation_state.select_next(),
            }
            OverlayInputResult::Consumed
        }
        FocusTarget::SearchPalette => {
            // TODO: implement search navigation
            OverlayInputResult::Consumed
        }
        // CommandBar doesn't have navigation (it's single-line)
        _ => OverlayInputResult::NotHandled,
    }
}

#[derive(Debug, Clone, Copy)]
pub enum NavigationDirection {
    Up,
    Down,
}

/// Check if a FocusTarget is a text-input overlay
pub fn is_input_overlay(target: &FocusTarget) -> bool {
    matches!(
        target,
        FocusTarget::CommandBar | FocusTarget::FindFilePalette | FocusTarget::SearchPalette
    )
}
