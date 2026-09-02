use crate::buffer::AppView;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusTarget, Focusable, PageFocusBuilder};
use crate::state::app::state::AppState;
use tui_pages::define_buttons;

define_buttons!(AuthButton {
    Login,
    Register,
    ChangePassword,
    ResetPassword,
    Return
});

#[derive(Default, Clone, Debug)]
pub struct AuthPageState;

impl ActionHandler for AuthPageState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        _action: &crate::interaction::action::ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        Ok(PageActionResult::unhandled())
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AuthButton::from_index(index) else {
            return Ok(PageActionResult::unhandled());
        };

        let view = match button {
            AuthButton::Login => AppView::Login,
            AuthButton::Register => AppView::Register,
            AuthButton::ChangePassword => AppView::ChangePassword,
            AuthButton::ResetPassword => AppView::ResetPassword,
            AuthButton::Return => AppView::Intro,
        };
        Ok(PageActionResult::app(AppAction::ReplaceCurrentBuffer(view)))
    }
}

impl Focusable for AuthPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .button(AuthButton::Login.index())
            .button(AuthButton::Register.index())
            .button(AuthButton::ChangePassword.index())
            .button(AuthButton::ResetPassword.index())
            .button(AuthButton::Return.index())
            .build()
    }
}
