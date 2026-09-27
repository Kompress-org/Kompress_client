// src/focus_manager/focusable.rs

use super::Control;

/// Builds client page declarations from framework focus targets and application state.
pub trait PageFocus: tui_pages::Focusable<Control> {
    fn section_item_count(&self, _app: &crate::state::app::state::AppState, _section: usize) -> usize {
        0
    }

    fn page_spec(&self, app: &crate::state::app::state::AppState) -> tui_pages::PageSpec<crate::modes::handlers::event::ClientTuiApplication> {
        crate::pages::widgets::page_spec(self.focus_targets(), |section| self.section_item_count(app, section))
    }
}
