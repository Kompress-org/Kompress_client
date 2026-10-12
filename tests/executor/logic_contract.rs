//! Pages return framework outcomes while domain operations stay in the client.
use crate::common::app_state;
use client::executor::handler::ActionHandler;
use client::focus_manager::FocusTarget;
use client::interaction::action::{KeybindAction, ResolvedAction};
use client::pages::login::{LoginButton, LoginFormState};
use client::pages::register::RegisterButton;
use tui_pages::ActionRouting;

#[test]
fn a_button_from_another_page_cannot_activate_a_same_position_control() {
    let mut page = LoginFormState::new();
    let outcome = page.handle_button(RegisterButton::Register.into()).unwrap();
    assert_eq!(outcome.routing, ActionRouting::Continue);
    assert!(outcome.effects.is_empty());
}

#[test]
fn unrelated_application_actions_pass_through_the_page_layer() {
    let mut page = LoginFormState::new();
    let outcome = page
        .handle_action(
            &app_state(),
            &FocusTarget::Button(LoginButton::Login.into()),
            &ResolvedAction::Keybind(KeybindAction::ToggleSidebar),
        )
        .unwrap();
    assert_eq!(outcome.routing, ActionRouting::Continue);
    assert!(outcome.effects.is_empty());
}

#[test]
fn button_effects_are_native_routing_outcomes() {
    let mut page = LoginFormState::new();
    let outcome: tui_pages::RoutingOutcome<client::executor::action::AppAction> =
        page.handle_button(LoginButton::Return.into()).unwrap();
    assert_eq!(outcome.routing, ActionRouting::Handled);
    assert!(matches!(
        outcome.effects.as_slice(),
        [client::executor::action::AppAction::LoginSecondary]
    ));
}
