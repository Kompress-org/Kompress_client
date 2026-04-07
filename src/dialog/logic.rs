// src/dialog/logic.rs

use crate::config::binds::config::Config;
use crate::dialog::state::{DialogResult, DialogState};
use crate::ui::handlers::context::DialogPurpose;
use crossterm::event::{Event, KeyCode, KeyEvent};

/// Handles only dialog navigation and selection.
/// It no longer mutates app/router/global state.
/// Returns a `DialogResult` indicating user's action.
pub fn handle_dialog_input(
    event: &Event,
    config: &Config,
    dialog: &mut DialogState,
) -> Option<DialogResult> {
    if let Event::Key(KeyEvent {
        code, modifiers, ..
    }) = event
    {
        // Esc always dismisses
        if *code == KeyCode::Esc {
            dialog.hide();
            return Some(DialogResult::Dismissed);
        }

        // Look up action from keybindings
        if let Some(action) = config.get_general_action(*code, *modifiers) {
            match action {
                "move_down" | "next_option" => {
                    dialog.next_button();
                }
                "move_up" | "previous_option" => {
                    dialog.previous_button();
                }
                "select" => {
                    let index = dialog.dialog_active_button_index;
                    if let Some(purpose) = dialog.purpose.clone() {
                        dialog.hide();
                        return Some(DialogResult::Selected { purpose, index });
                    }
                    // Fallback: dismiss if no purpose
                    dialog.hide();
                    return Some(DialogResult::Dismissed);
                }
                _ => {}
            }
        }
    }
    None
}
