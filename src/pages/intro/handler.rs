// src/pages/intro/handler.rs

use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt, FocusTarget};
use crate::interaction::action::KeybindDefaults;
use crate::navigation::{Page, Router};
use tui_pages::RoutingOutcome;

pub fn handle_intro_nav(
    nav: &KeybindDefaults,
    orchestrator: &ClientFocusManager,
    router: &mut Router,
) -> RoutingOutcome<AppAction> {
    // Only handle when on Intro page
    let Page::Intro(page) = &mut router.current else {
        return RoutingOutcome::continue_routing();
    };

    // Only handle when a button is focused
    let Some(FocusTarget::Button(index)) = orchestrator.current_target() else {
        return RoutingOutcome::continue_routing();
    };

    match nav {
        KeybindDefaults::Select => match page.handle_button(index) {
            Ok(result) => result
                .app_action
                .map(RoutingOutcome::effect)
                .unwrap_or_else(RoutingOutcome::none),
            Err(e) => {
                tracing::error!("Intro button error: {}", e);
                RoutingOutcome::none()
            }
        },
        _ => RoutingOutcome::continue_routing(),
    }
}
