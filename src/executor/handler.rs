// src/executor/handler.rs
use crate::executor::action::AppAction;
use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::interaction::action::ResolvedAction;
use crate::state::app::state::AppState;
use anyhow;
use tui_pages::ActionRouting;

#[derive(Debug)]
pub struct PageActionResult {
    pub routing: ActionRouting,
    pub app_action: Option<AppAction>,
    pub focus_intent: Option<FocusIntent>,
}

impl Default for PageActionResult {
    fn default() -> Self {
        Self {
            routing: ActionRouting::Handled,
            app_action: None,
            focus_intent: None,
        }
    }
}

impl PageActionResult {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn unhandled() -> Self {
        Self {
            routing: ActionRouting::Continue,
            app_action: None,
            focus_intent: None,
        }
    }

    pub fn app(action: AppAction) -> Self {
        Self {
            routing: ActionRouting::Handled,
            app_action: Some(action),
            focus_intent: None,
        }
    }

    pub fn focus(intent: FocusIntent) -> Self {
        Self {
            routing: ActionRouting::Handled,
            app_action: None,
            focus_intent: Some(intent),
        }
    }

    pub fn with(app_action: Option<AppAction>, focus_intent: Option<FocusIntent>) -> Self {
        Self {
            routing: ActionRouting::Handled,
            app_action,
            focus_intent,
        }
    }
}

impl From<Option<AppAction>> for PageActionResult {
    fn from(value: Option<AppAction>) -> Self {
        match value {
            Some(action) => Self::app(action),
            None => Self::unhandled(),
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
    fn handle_button(&mut self, _button: crate::focus_manager::PageButton) -> anyhow::Result<PageActionResult> {
        Ok(PageActionResult::unhandled())
    }
}
