// src/tui/functions/intro.rs
use crate::state::app::state::AppState;

pub fn handle_intro_selection(app_state: &mut AppState, index: usize) {
    match index { // Use index directly
        0 => { // Continue
            app_state.ui.show_form = true;
            app_state.ui.show_admin = false;
            app_state.ui.show_login = false;
        }
        1 => { // Admin
            app_state.ui.show_form = false;
            app_state.ui.show_admin = true;
            app_state.ui.show_login = false;
        }
        2 => { // Login
            app_state.ui.show_form = false;
            app_state.ui.show_admin = false;
            app_state.ui.show_login = true;
        }
        3 => { // Register
            app_state.ui.show_intro = false;
            app_state.ui.show_register = true;
            app_state.ui.focus_outside_canvas = false;
            app_state.focused_button_index = 0;
        }
        _ => {}
    }
    app_state.ui.show_intro = false;
}

