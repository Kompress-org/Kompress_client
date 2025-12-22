// src/pages/admin_panel/add_logic/outcome.rs

use crate::pages::admin_panel::add_logic::state::AddLogicFocus;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddLogicOutcome {
    FocusChanged(String),
    EnterFullscreen,
    ExitFullscreen,
    MoveTo(AddLogicFocus),
    SavePressed,
    CancelPressed,
    None,
}
