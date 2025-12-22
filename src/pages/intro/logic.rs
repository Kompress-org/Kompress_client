// src/pages/intro/logic.rs
use crate::state::app::state::AppState;
use crate::buffer::state::{AppView, BufferState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntroOutcome {
    NavigateTo(AppView),
    None,
}

/// Handles intro screen selection by updating view history and managing focus state.
/// 0: Continue (restores last form or default)
/// 1: Admin view
/// 2: Login view
/// 3: Register view (with focus reset)
pub fn handle_intro_selection(
    fallback_path: Option<String>,
    index: usize,
) -> IntroOutcome {
    match index {
        0 => {
            if let Some(path) = fallback_path {
                IntroOutcome::NavigateTo(AppView::Form(path))
            } else {
                IntroOutcome::None
            }
        }
        1 => IntroOutcome::NavigateTo(AppView::Admin),
        2 => IntroOutcome::NavigateTo(AppView::Login),
        3 => IntroOutcome::NavigateTo(AppView::Register),
        _ => IntroOutcome::None,
    }
}
