// src/pages/intro/handler.rs

use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt, FocusTarget};
use crate::interaction::action::KeybindDefaults;
use crate::interaction::action::KeybindAction;
use crate::navigation::{Page, Router};
use tui_pages::RoutingOutcome;

pub fn handle_intro_nav(
    nav: &KeybindDefaults,
    orchestrator: &ClientFocusManager,
    router: &mut Router,
    state: &mut crate::state::app::state::AppState,
) -> RoutingOutcome<AppAction> {
    // Only handle when on Intro page
    let Page::Intro(page) = &mut router.current else {
        return RoutingOutcome::continue_routing();
    };

    if matches!(nav, KeybindDefaults::Select)
        && state.ui.show_sidebar
        && matches!(
            orchestrator.current_target(),
            Some(FocusTarget::Button(index)) if index == super::IntroButton::Continue.index()
        )
    {
        if let Some(number) = page.take_table_number() {
            let targets = crate::sidebar::sidebar_table_targets(
                &state.profile_tree,
                state.selected_profile.as_deref(),
            );
            if let Some(target) = number.checked_sub(1).and_then(|index| targets.get(index)) {
                return RoutingOutcome::effect(AppAction::Navigate(crate::buffer::AppView::Form(
                    format!("{}/{}", target.profile_name, target.table_name),
                )));
            }
            state.interaction.command_message = crate::tr!(
                "intro-table-number-invalid",
                "number" => number.to_string()
            );
            return RoutingOutcome::none();
        }
    } else if !state.ui.show_sidebar {
        page.table_number_input.clear();
    }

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

pub fn handle_intro_table_input(
    action: &KeybindAction,
    router: &mut Router,
) -> RoutingOutcome<AppAction> {
    let Page::Intro(page) = &mut router.current else {
        return RoutingOutcome::continue_routing();
    };

    match action {
        KeybindAction::IntroTableDigit(digit) => {
            page.push_table_number_digit(char::from(b'0' + *digit));
            RoutingOutcome::none()
        }
        KeybindAction::IntroTableBackspace => {
            page.pop_table_number_digit();
            RoutingOutcome::none()
        }
        _ => RoutingOutcome::continue_routing(),
    }
}
