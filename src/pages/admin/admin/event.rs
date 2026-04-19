// src/pages/admin/admin/event.rs
use anyhow::Result;
use crossterm::event::KeyEvent;

use crate::buffer::state::BufferState;
use crate::config::binds::config::Config;
use crate::navigation::{Page, Router};
use crate::pages::admin::main::logic;
use crate::state::app::state::AppState;

fn to_movement_action(action: &str) -> Option<crate::movement::MovementAction> {
    use crate::movement::MovementAction;
    match action {
        "up" => Some(MovementAction::Up),
        "down" => Some(MovementAction::Down),
        "left" => Some(MovementAction::Left),
        "right" => Some(MovementAction::Right),
        "next" => Some(MovementAction::Next),
        "previous" => Some(MovementAction::Previous),
        "select" => Some(MovementAction::Select),
        "esc" => Some(MovementAction::Esc),
        _ => None,
    }
}

/// Handle all Admin page-specific key events (movement + actions).
/// Returns true if the key was handled (so the caller should stop propagation).
pub fn handle_admin_event(
    key_event: KeyEvent,
    config: &Config,
    app_state: &mut AppState,
    buffer_state: &mut BufferState,
    router: &mut Router,
    command_message: &mut String,
) -> Result<bool> {
    if let Page::Admin(admin_state) = &mut router.current {
        // TODO this has to get decoupled when doing movement decoupling
        if let Some(act) = config.get_general_action(key_event.code, key_event.modifiers) {
            if let Some(ma) = to_movement_action(&act) {
                if admin_state.handle_movement(app_state, ma, &None).is_some() {
                    return Ok(true);
                }
            }
        }

        let outcome = logic::decide_admin_navigation_action(key_event, config, admin_state);
        logic::execute_admin_navigation(outcome, app_state, buffer_state, router, command_message);
        return Ok(true);
    }

    Ok(false)
}
