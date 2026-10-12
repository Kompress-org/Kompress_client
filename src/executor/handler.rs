// src/executor/handler.rs
use crate::executor::action::AppAction;
use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::interaction::action::ResolvedAction;
use crate::state::app::state::AppState;
use anyhow;

pub type PageOutcome = tui_pages::RoutingOutcome<AppAction>;

pub fn app(action: AppAction) -> PageOutcome {
    PageOutcome::effect(action)
}

pub fn focus(intent: FocusIntent) -> PageOutcome {
    PageOutcome::effect(AppAction::Ui(tui_pages::TuiEffect::Focus(intent)))
}

pub fn from_action(action: Option<AppAction>) -> PageOutcome {
    action
        .map(app)
        .unwrap_or_else(PageOutcome::continue_routing)
}

/// Common interface to deliver high‑level actions to pages or components.
pub trait ActionHandler {
    /// Handle keybind actions (Save, Revert, etc.)
    fn handle_action(
        &mut self,
        app_state: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome>;

    /// Handle button activation (called when Select is pressed on a button)
    fn handle_button(
        &mut self,
        _button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        Ok(PageOutcome::continue_routing())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub trait PageOutcomeExt {
        fn app_action(&self) -> Option<AppAction>;
        fn focus_intent(&self) -> Option<FocusIntent>;
    }

    impl PageOutcomeExt for PageOutcome {
        fn app_action(&self) -> Option<AppAction> {
            self.effects
                .iter()
                .find(|action| !matches!(action, AppAction::Ui(_)))
                .cloned()
        }

        fn focus_intent(&self) -> Option<FocusIntent> {
            self.effects.iter().find_map(|action| match action {
                AppAction::Ui(tui_pages::TuiEffect::Focus(intent)) => Some(intent.clone()),
                _ => None,
            })
        }
    }
}
