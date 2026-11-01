// src/pages/keybindings/state.rs

use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::{ClientPageSpec, FocusTarget};
use crate::interaction::action::ResolvedAction;
use crate::state::app::state::AppState;
use ratatui::widgets::TableState;

pub const KEYBINDINGS_SECTION: tui_pages::SectionId = tui_pages::SectionId(0);

#[derive(Debug, Default)]
pub struct KeybindingsPageState {
    pub table: TableState,
    /// The selected row, kept for coming back to this page.
    pub item: usize,
}

impl KeybindingsPageState {
    pub fn page_spec(&self, app: &AppState) -> ClientPageSpec {
        ClientPageSpec::new().section(KEYBINDINGS_SECTION, app.keybindings.row_count())
    }
}

impl ActionHandler for KeybindingsPageState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        if matches!(action, ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)) {
            return Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer));
        }
        Ok(PageOutcome::continue_routing())
    }
}
