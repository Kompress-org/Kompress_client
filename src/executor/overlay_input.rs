use crate::focus_manager::FocusTarget;
use crate::interaction::action::ResolvedAction;
use crate::modes::general::command_navigation::NavigationState;
use crate::state::app::state::AppState;
use tui_pages::CommandResolver;

#[derive(Debug, Clone)]
pub enum OverlayInputResult {
    Consumed,
    Close,
    Submit(OverlaySubmission),
    NotHandled,
}

#[derive(Debug, Clone)]
pub enum OverlaySubmission {
    Command(String),
    NavigateToPath(String),
    Search(String),
}

pub fn route_char(
    target: &FocusTarget,
    c: char,
    state: &mut AppState,
    command_resolver: &mut CommandResolver<ResolvedAction>,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::CommandBar => {
            state.interaction.command_input.push_char(c);
            command_resolver.touch();
            state
                .interaction
                .command_input
                .refresh_completions(&command_resolver.registry);
            OverlayInputResult::Consumed
        }
        FocusTarget::FindFilePalette => {
            navigation_state.type_char(c);
            state.interaction.command_message.clear();
            OverlayInputResult::Consumed
        }
        FocusTarget::SearchPalette => OverlayInputResult::Consumed,
        _ => OverlayInputResult::NotHandled,
    }
}

pub fn route_backspace(
    target: &FocusTarget,
    state: &mut AppState,
    command_resolver: &mut CommandResolver<ResolvedAction>,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::CommandBar => {
            state.interaction.command_input.backspace();
            command_resolver.touch();
            state
                .interaction
                .command_input
                .refresh_completions(&command_resolver.registry);
            OverlayInputResult::Consumed
        }
        FocusTarget::FindFilePalette => {
            navigation_state.backspace();
            OverlayInputResult::Consumed
        }
        FocusTarget::SearchPalette => OverlayInputResult::Consumed,
        _ => OverlayInputResult::NotHandled,
    }
}

pub fn route_submit(
    target: &FocusTarget,
    state: &mut AppState,
    navigation_state: &mut NavigationState,
) -> OverlayInputResult {
    match target {
        FocusTarget::CommandBar => {
            let cmd = state.interaction.command_input.text().trim().to_string();
            OverlayInputResult::Submit(OverlaySubmission::Command(cmd))
        }
        FocusTarget::FindFilePalette => {
            if let Some(path) = navigation_state.get_selected_path() {
                OverlayInputResult::Submit(OverlaySubmission::NavigateToPath(path))
            } else {
                OverlayInputResult::Close
            }
        }
        FocusTarget::SearchPalette => OverlayInputResult::Close,
        _ => OverlayInputResult::NotHandled,
    }
}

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
        FocusTarget::SearchPalette => OverlayInputResult::Consumed,
        _ => OverlayInputResult::NotHandled,
    }
}

#[derive(Debug, Clone, Copy)]
pub enum NavigationDirection {
    Up,
    Down,
}

pub fn is_input_overlay(target: &FocusTarget) -> bool {
    matches!(
        target,
        FocusTarget::CommandBar | FocusTarget::FindFilePalette | FocusTarget::SearchPalette
    )
}
