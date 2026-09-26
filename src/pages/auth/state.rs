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
    SshKeys,
    Security,
    ResetPassword,
    Logout,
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

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageActionResult> {
        let crate::focus_manager::PageButton::Auth(button) = button else {
            return Ok(PageActionResult::unhandled());
        };

        match button {
            AuthButton::Security => Ok(PageActionResult::app(AppAction::ReplaceCurrentBuffer(AppView::Security))),
            AuthButton::SshKeys => Ok(PageActionResult::app(AppAction::ReplaceCurrentBuffer(AppView::SshKeys))),
            AuthButton::Logout => Ok(PageActionResult::app(AppAction::Logout)),
            AuthButton::Login => Ok(PageActionResult::app(AppAction::ReplaceCurrentBuffer(
                AppView::Login,
            ))),
            AuthButton::Register => Ok(PageActionResult::app(AppAction::ReplaceCurrentBuffer(
                AppView::Register,
            ))),
            AuthButton::ChangePassword => Ok(PageActionResult::app(
                AppAction::ReplaceCurrentBuffer(AppView::ChangePassword),
            )),
            AuthButton::ResetPassword => Ok(PageActionResult::app(
                AppAction::ReplaceCurrentBuffer(AppView::ResetPassword),
            )),
            AuthButton::Return => Ok(PageActionResult::app(AppAction::ReplaceCurrentBuffer(
                AppView::Intro,
            ))),
        }
    }
}

impl Focusable for AuthPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        self.focus_targets_for_auth(true)
    }
}

impl AuthPageState {
    pub fn focus_targets_for_auth(&self, is_authenticated: bool) -> Vec<FocusTarget> {
        let mut builder = PageFocusBuilder::new()
            .button(AuthButton::Login.into())
            .button(AuthButton::Register.into())
            .button(AuthButton::ChangePassword.into())
            .button(AuthButton::ResetPassword.into());
        if is_authenticated {
            builder = builder.button(AuthButton::Security.into()).button(AuthButton::SshKeys.into()).button(AuthButton::Logout.into());
        }
        builder.button(AuthButton::Return.into()).build()
    }
}
