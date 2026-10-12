use crate::buffer::AppView;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::{ClientPageSpec, FocusTarget};
use crate::interaction::action::ResolvedAction;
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
        _action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        Ok(PageOutcome::continue_routing())
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::Auth(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            AuthButton::Security => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(AppView::Security),
            )),
            AuthButton::SshKeys => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(AppView::SshKeys),
            )),
            AuthButton::Logout => Ok(crate::executor::handler::app(AppAction::Logout)),
            AuthButton::Login => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(AppView::Login),
            )),
            AuthButton::Register => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(AppView::Register),
            )),
            AuthButton::ChangePassword => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(AppView::ChangePassword),
            )),
            AuthButton::ResetPassword => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(AppView::ResetPassword),
            )),
            AuthButton::Return => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(AppView::Intro),
            )),
        }
    }
}

impl AuthPageState {
    pub fn page_spec(&self, app: &AppState) -> crate::focus_manager::ClientPageSpec {
        let mut builder = ClientPageSpec::new()
            .button(
                AuthButton::Login.into(),
                ResolvedAction::Activate(AuthButton::Login.into()),
            )
            .button(
                AuthButton::Register.into(),
                ResolvedAction::Activate(AuthButton::Register.into()),
            )
            .button(
                AuthButton::ChangePassword.into(),
                ResolvedAction::Activate(AuthButton::ChangePassword.into()),
            )
            .button(
                AuthButton::ResetPassword.into(),
                ResolvedAction::Activate(AuthButton::ResetPassword.into()),
            );
        if app.auth_state.auth_token.is_some() {
            builder = builder
                .button(
                    AuthButton::Security.into(),
                    ResolvedAction::Activate(AuthButton::Security.into()),
                )
                .button(
                    AuthButton::SshKeys.into(),
                    ResolvedAction::Activate(AuthButton::SshKeys.into()),
                )
                .button(
                    AuthButton::Logout.into(),
                    ResolvedAction::Activate(AuthButton::Logout.into()),
                );
        }
        builder.button(
            AuthButton::Return.into(),
            ResolvedAction::Activate(AuthButton::Return.into()),
        )
    }
}
