// src/state/pages/intro.rs
use crate::buffer::{AppView, PrintPreviewData};
use tui_pages::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::FocusTarget;
use crate::focus_manager::Focusable;
use crate::state::app::state::AppState;

define_buttons!(IntroButton {
    Continue,
    Admin,
    Login,
    Register,
    DocumentArchive
});

#[derive(Default, Clone, Debug)]
pub struct IntroState {}

impl IntroState {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ActionHandler for IntroState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        _action: &crate::interaction::action::ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        // Intro does not process keybinds directly
        Ok(PageActionResult::none())
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = IntroButton::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        let action = match button {
            IntroButton::Continue => AppAction::ContinueSelectedProfile,
            IntroButton::Admin => AppAction::Navigate(AppView::Admin),
            IntroButton::Login => AppAction::Navigate(AppView::Login),
            IntroButton::Register => AppAction::Navigate(AppView::Register),
            IntroButton::DocumentArchive => AppAction::Navigate(AppView::PrintPreview {
                data: PrintPreviewData::empty(),
            }),
        };
        Ok(PageActionResult::app(action))
    }
}

impl Focusable for IntroState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        crate::focus_manager::PageFocusBuilder::new()
            .button(IntroButton::Continue.index())
            .button(IntroButton::Admin.index())
            .button(IntroButton::Login.index())
            .button(IntroButton::Register.index())
            .button(IntroButton::DocumentArchive.index())
            .build()
    }
}
