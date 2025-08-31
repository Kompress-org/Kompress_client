// src/pages/register/event.rs
use anyhow::Result;
use crossterm::event::{Event, KeyCode, KeyModifiers};
use canvas::{keymap::KeyEventOutcome, AppMode as CanvasMode};
use canvas::DataProvider;
use crate::{
    state::app::state::AppState,
    pages::register::RegisterFormState,
    modes::handlers::event::EventOutcome,
};

/// Handles all Register page-specific events.
/// Return a non-empty Ok(message) only when the page actually consumed the key,
/// otherwise return Ok("") to let global handling proceed.
pub fn handle_register_event(
    event: Event,
    app_state: &mut AppState,
    register_page: &mut RegisterFormState,
)-> Result<EventOutcome> {
    if let Event::Key(key_event) = event {
        let key_code = key_event.code;
        let modifiers = key_event.modifiers;

        // From buttons (outside) back into the canvas (ReadOnly) with Up/k from the left-most button
        if register_page.focus_outside_canvas
            && register_page.focused_button_index == 0
            && matches!(key_code, KeyCode::Up | KeyCode::Char('k'))
            && modifiers.is_empty()
        {
            register_page.focus_outside_canvas = false;
            // Keep global in sync for now (cursor styling elsewhere still reads it)
            app_state.ui.focus_outside_canvas = false;
            register_page.editor.set_mode(CanvasMode::ReadOnly);
            return Ok(EventOutcome::Ok(String::new()));
        }

        // Focus handoff: inside canvas → buttons
        if !register_page.focus_outside_canvas {
            let last_idx = register_page.editor.data_provider().field_count().saturating_sub(1);
            let at_last = register_page.editor.current_field() >= last_idx;
            if register_page.editor.mode() == CanvasMode::ReadOnly
                && at_last
                && matches!(
                    (key_code, modifiers),
                    (KeyCode::Char('j'), KeyModifiers::NONE) | (KeyCode::Down, _)
                )
            {
                register_page.focus_outside_canvas = true;
                register_page.focused_button_index = 0; // focus "Register" button
                // Keep global in sync for now
                app_state.ui.focus_outside_canvas = true;
                app_state.focused_button_index = 0;
                register_page.editor.set_mode(CanvasMode::ReadOnly);
                return Ok(EventOutcome::Ok("Focus moved to buttons".into()));
            }
        }

        // Forward to canvas if focus is inside
        if !register_page.focus_outside_canvas {
            match register_page.handle_key_event(key_event) {
                KeyEventOutcome::Consumed(Some(msg)) => {
                    return Ok(EventOutcome::Ok(msg));
                }
                KeyEventOutcome::Consumed(None) => {
                    return Ok(EventOutcome::Ok("Register input updated".into()));
                }
                KeyEventOutcome::Pending => {
                    return Ok(EventOutcome::Ok("Waiting for next key...".into()));
                }
                KeyEventOutcome::NotMatched => {
                    // fall through
                }
            }
        }
    }
    Ok(EventOutcome::Ok(String::new()))
}
