// src/pages/login/state.rs

use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::ClientPageSpec;
use crate::focus_manager::FORM_EDITOR;
use crate::focus_manager::FocusTarget;
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::state::app::state::AppState;
use crate::ui::DialogPurpose;
use tui_pages::canvas::FormEditor;
use tui_pages::canvas::{AppMode, DataProvider};
use tui_pages::define_buttons;

define_buttons!(LoginButton {
    Login,
    SshKey,
    Connections,
    Return
});

#[derive(Clone)]
pub struct LoginState {
    pub username: String,
    pub password: String,
    password_display: String,
    pub remember_device: String,
    pub has_unsaved_changes: bool,
    pub login_request_pending: bool,
    pub app_mode: AppMode,
}

impl std::fmt::Debug for LoginState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginState")
            .field("login_request_pending", &self.login_request_pending)
            .finish_non_exhaustive()
    }
}

impl Default for LoginState {
    fn default() -> Self {
        Self {
            username: String::new(),
            password: String::new(),
            password_display: String::new(),
            remember_device: if crate::connection_management::default_remember() {
                "yes"
            } else {
                "no"
            }
            .into(),
            has_unsaved_changes: false,
            login_request_pending: false,
            app_mode: tui_pages::canvas::AppMode::Ins,
        }
    }
}

impl LoginState {
    pub fn new() -> Self {
        Self {
            app_mode: tui_pages::canvas::AppMode::Ins,
            ..Default::default()
        }
    }

    pub fn current_mode(&self) -> AppMode {
        self.app_mode
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.has_unsaved_changes
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.has_unsaved_changes = changed;
    }
}

// Implement DataProvider for LoginState
impl DataProvider for LoginState {
    fn field_count(&self) -> usize {
        3
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            0 => "Username/Email",
            1 => "Password",
            2 => "Keep signed in (yes/no)",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.username,
            1 => &self.password,
            2 => &self.remember_device,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.username = value,
            1 => {
                self.password_display = "•".repeat(value.chars().count());
                self.password = value;
            }
            2 => self.remember_device = value,
            _ => {}
        }
        self.has_unsaved_changes = true;
    }

    fn display_value(&self, index: usize) -> Option<&str> {
        (index == 1).then_some(self.password_display.as_str())
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        false // Login form doesn't support suggestions
    }
}

/// Wrapper that owns both the raw login state and its editor
#[derive(Debug, Default)]
pub struct LoginFormState {
    pub state: LoginState,
    pub editor: FormEditor<LoginState>,
}

impl crate::pages::widgets::PageCanvasWidgets for LoginFormState {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a AppState,
        _focus: Option<&FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == FORM_EDITOR).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus: Option<&FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == FORM_EDITOR)
            .then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
    }
}

impl LoginFormState {
    /// Sync the editor's data provider back into our state
    pub fn sync_from_editor(&mut self) {
        // FormEditor holds the authoritative data
        let dp = self.editor.data_provider();
        self.state = dp.clone(); // LoginState implements Clone
    }

    /// Create a new LoginFormState with default LoginState and FormEditor
    pub fn new() -> Self {
        let state = LoginState::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }

    // Delegates to LoginState fields

    pub fn username(&self) -> &str {
        &self.state.username
    }

    pub fn username_mut(&mut self) -> &mut String {
        &mut self.state.username
    }

    pub fn password(&self) -> &str {
        &self.state.password
    }

    pub fn password_mut(&mut self) -> &mut String {
        &mut self.state.password
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.state.has_unsaved_changes
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
    }

    pub fn clear(&mut self) {
        self.state.username.clear();
        self.state.password.clear();
        self.state.password_display.clear();
        self.state.has_unsaved_changes = false;
        self.state.login_request_pending = false;
    }

    // Delegates to FormEditor

    pub fn mode(&self) -> AppMode {
        self.editor.mode()
    }

    pub fn cursor_position(&self) -> usize {
        self.editor.cursor_position()
    }

    pub fn handle_key_event(
        &mut self,
        key_event: crossterm::event::KeyEvent,
    ) -> tui_pages::canvas::KeyEventOutcome {
        self.editor.handle_key_event(key_event)
    }
}

impl ActionHandler for LoginFormState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save) => {
                self.try_login().map(crate::executor::handler::from_action)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                self.clear();
                Ok(crate::executor::handler::app(AppAction::HideDialog))
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::Login(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            LoginButton::Login => self.try_login().map(crate::executor::handler::from_action),
            LoginButton::SshKey => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::SshLogin),
            )),
            LoginButton::Connections => Ok(crate::executor::handler::app(AppAction::Navigate(
                crate::buffer::AppView::Connections,
            ))),
            LoginButton::Return => Ok(crate::executor::handler::app(AppAction::LoginSecondary)),
        }
    }
}

impl LoginFormState {
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        // vec![
        //     FocusTarget::CanvasField(0), // Canvas as ONE target (placeholder index)
        //     FocusTarget::Button(crate::focus_manager::Control::Button("login".into())),
        //     FocusTarget::Button(crate::focus_manager::Control::Button("return".into())),
        // ]

        ClientPageSpec::new()
            .target(FocusTarget::Component(FORM_EDITOR))
            .button(
                LoginButton::Login.into(),
                ResolvedAction::Activate(LoginButton::Login.into()),
            )
            .button(
                LoginButton::SshKey.into(),
                ResolvedAction::Activate(LoginButton::SshKey.into()),
            )
            .button(
                LoginButton::Connections.into(),
                ResolvedAction::Activate(LoginButton::Connections.into()),
            )
            .button(
                LoginButton::Return.into(),
                ResolvedAction::Activate(LoginButton::Return.into()),
            )
    }
}

impl LoginFormState {
    /// Shared login logic for both Save keybind and Login button
    fn try_login(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        let username = self.username().trim().to_string();
        let password = self.password().to_string();
        let remember = crate::connection_management::remember_choice(&self.state.remember_device)?;

        if username.is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-login-error-title"),
                message: crate::tr!("error-username-empty"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerLogin {
            username,
            password,
            remember,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::executor::handler::tests::PageOutcomeExt as _;

    #[test]
    fn login_submits_credentials_without_owning_a_connection_check() {
        let mut page = LoginFormState::new();
        page.editor.data_provider_mut().username = "alice".into();
        page.editor
            .data_provider_mut()
            .set_field_value(1, "password".into());
        assert!(
            matches!(page.try_login().unwrap(), Some(AppAction::TriggerLogin { username, password, .. })
            if username == "alice" && password == "password")
        );
    }

    #[test]
    fn login_keeps_ssh_and_connections_navigation() {
        let mut page = LoginFormState::new();
        assert!(matches!(
            page.handle_button(LoginButton::Connections.into())
                .unwrap()
                .app_action(),
            Some(AppAction::Navigate(crate::buffer::AppView::Connections))
        ));
        assert!(matches!(
            page.handle_button(LoginButton::SshKey.into())
                .unwrap()
                .app_action(),
            Some(AppAction::ReplaceCurrentBuffer(
                crate::buffer::AppView::SshLogin
            ))
        ));
    }
}
