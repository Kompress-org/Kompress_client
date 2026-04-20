// src/executor/handler.rs
use crate::action_engine::canvas_action::ResolvedAction;
use crate::executor::action::AppAction;
use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::state::app::state::AppState;
use anyhow;

#[derive(Debug, Default)]
pub struct PageActionResult {
    pub app_action: Option<AppAction>,
    pub focus_intent: Option<FocusIntent>,
}

impl PageActionResult {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn app(action: AppAction) -> Self {
        Self {
            app_action: Some(action),
            focus_intent: None,
        }
    }

    pub fn focus(intent: FocusIntent) -> Self {
        Self {
            app_action: None,
            focus_intent: Some(intent),
        }
    }

    pub fn with(app_action: Option<AppAction>, focus_intent: Option<FocusIntent>) -> Self {
        Self {
            app_action,
            focus_intent,
        }
    }
}

impl From<Option<AppAction>> for PageActionResult {
    fn from(value: Option<AppAction>) -> Self {
        Self {
            app_action: value,
            focus_intent: None,
        }
    }
}

/// Common interface to deliver high‑level actions to pages or components.
pub trait ActionHandler {
    /// Handle keybind actions (Save, Revert, etc.)
    fn handle_action(
        &mut self,
        app_state: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult>;

    /// Handle button activation (called when Select is pressed on a button)
    fn handle_button(&mut self, _index: usize) -> anyhow::Result<PageActionResult> {
        Ok(PageActionResult::none())
    }
}
