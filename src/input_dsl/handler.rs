use crate::state::app::state::AppState;
use crate::pages::{Router, Page};

/// Trait for any page or component that can receive string-based input actions.
pub trait LocalBindHandler {
    fn handle_bind(&mut self, action: &str, app_state: &mut AppState) -> bool;
}

/// High-level router for keybind dispatch. Decides which page or UI element owns focus.
pub struct BindHandler;

impl BindHandler {
    pub fn dispatch(action: &str, app_state: &mut AppState, router: &mut Router) -> bool {
        tracing::info!("BindHandler dispatch: '{}'", action);

        // 1️⃣  Global UI toggles (sidebar, palettes, dialogs)
        match action {
            "toggle_sidebar" => {
                app_state.ui.show_sidebar = !app_state.ui.show_sidebar;
                tracing::info!("Sidebar {}", if app_state.ui.show_sidebar { "shown" } else { "hidden" });
                return true;
            }
            "toggle_buffer_list" => {
                app_state.ui.show_buffer_list = !app_state.ui.show_buffer_list;
                tracing::info!("Buffer list {}", if app_state.ui.show_buffer_list { "shown" } else { "hidden" });
                return true;
            }
            "open_search" => {
                app_state.ui.show_search_palette = !app_state.ui.show_search_palette;
                tracing::info!("Search palette {}", if app_state.ui.show_search_palette { "shown" } else { "hidden" });
                return true;
            }
            _ => {}
        }

        // 2️⃣  Page‑specific actions via Router focus
        match &mut router.current {
            Page::Login(page) => {
                page.handle_key_event_from_bind(action, app_state)
            }
            Page::Register(page) => {
                page.handle_key_event_from_bind(action, app_state)
            }
            Page::AddLogic(page) => {
                page.handle_key_event_from_bind(action, app_state)
            }
            Page::AddTable(page) => {
                page.handle_key_event_from_bind(action, app_state)
            }
            Page::Admin(_) | Page::Intro(_) | Page::Form(_) => {
                // No special binds yet (later: form editor or canvas)
                false
            }
        }
    }
}
