// src/pages/intro/handler.rs

use crate::action_engine::canvas_action::KeybindDefaults;
use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler;
use crate::focus_manager::FocusTarget;
use crate::navigation::{Page, Router};

/// Returns Some(action) if handled, None to fall through to default
pub fn handle_intro_nav(
    nav: &KeybindDefaults,
    orchestrator: &InputOrchestrator,
    router: &mut Router,
) -> Option<Option<AppAction>> {
    // Only handle when on Intro page
    let Page::Intro(page) = &mut router.current else {
        return None;
    };

    // Only handle when a button is focused
    let Some(FocusTarget::Button(index)) = orchestrator.focus().current() else {
        return None;
    };

    match nav {
        KeybindDefaults::Select => {
            match page.handle_button(index) {
                Ok(Some(action)) => Some(Some(action)),
                Ok(None) => Some(None),
                Err(e) => {
                    tracing::error!("Intro button error: {}", e);
                    Some(None)
                }
            }
        }
        _ => None, // Other nav keys fall through to default
    }
}
