// src/executor/handler.rs
use crate::executor::action::AppAction;
use crate::action_engine::canvas_action::ResolvedAction;
use anyhow;

/// Common interface to deliver high‑level actions to pages or components.
pub trait ActionHandler {
    /// Handle keybind actions (Save, Revert, etc.)
    fn handle_action(&mut self, action: &ResolvedAction) -> anyhow::Result<Option<AppAction>>;
    
    /// Handle button activation (called when Select is pressed on a button)
    fn handle_button(&mut self, index: usize) -> anyhow::Result<Option<AppAction>> {
        Ok(None) // default: no button handling
    }
}
