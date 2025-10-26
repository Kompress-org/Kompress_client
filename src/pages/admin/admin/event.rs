// src/pages/admin/admin/event.rs
use anyhow::Result;
use crossterm::event::KeyEvent;

use crate::buffer::state::BufferState;
use crate::config::binds::config::Config;
use crate::pages::admin::main::logic::handle_admin_navigation;
use crate::state::app::state::AppState;
use crate::pages::routing::{Router, Page};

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
        // 1) Map general action to MovementAction (same mapping used in event.rs)
        let movement_action = if let Some(act) =
            config.get_general_action(key_event.code, key_event.modifiers)
        {
            use crate::movement::MovementAction;
            match act {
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
        } else {
            None
        };

        if let Some(ma) = movement_action {
            if admin_state.handle_movement(app_state, ma) {
                return Ok(true);
            }
        }

        // 2) Rich Admin navigation (buttons, selections, etc.)
        if handle_admin_navigation(
            key_event,
            config,
            app_state,
            buffer_state,
            router,
            command_message,
        ) {
            return Ok(true);
        }

        // If we reached here, nothing was handled
        return Ok(false);
    }

    Ok(false)
}
