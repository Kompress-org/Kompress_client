// src/pages/login/state.rs

use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusTarget, Focusable};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::state::app::state::AppState;
use crate::ui::DialogPurpose;
use tui_pages::canvas::FormEditor;
use tui_pages::canvas::{AppMode, DataProvider};
use tui_pages::define_buttons;

define_buttons!(LoginButton { Login, SshKey, Connections, Return, Retry });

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
        f.debug_struct("LoginState").field("login_request_pending", &self.login_request_pending).finish_non_exhaustive()
    }
}

impl Default for LoginState {
    fn default() -> Self {
        Self {
            username: String::new(),
            password: String::new(),
            password_display: String::new(),
            remember_device: if crate::connection_management::default_remember() { "yes" } else { "no" }.into(),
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
            1 => { self.password_display = "•".repeat(value.chars().count()); self.password = value; },
            2 => self.remember_device = value,
            _ => {}
        }
        self.has_unsaved_changes = true;
    }

    fn display_value(&self, index: usize) -> Option<&str> { (index == 1).then_some(self.password_display.as_str()) }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        false // Login form doesn't support suggestions
    }
}

/// Wrapper that owns both the raw login state and its editor
#[derive(Debug, Default)]
pub struct LoginFormState {
    pub state: LoginState,
    pub editor: FormEditor<LoginState>,
    pub(crate) connection: crate::connection_management::login::LoginConnection,
    mode: PageMode,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum PageMode {
    Welcome,
    #[default]
    SignIn,
}

impl crate::pages::widgets::PageCanvasWidgets for LoginFormState {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (!self.is_welcome() && id == 0).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (!self.is_welcome() && id == 0).then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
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
        Self { state, editor, connection: Default::default(), mode: PageMode::SignIn }
    }

    pub(crate) fn welcome() -> Self {
        Self { mode: PageMode::Welcome, ..Self::new() }
    }

    pub(crate) fn is_welcome(&self) -> bool { self.mode == PageMode::Welcome }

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
    ) -> anyhow::Result<PageActionResult> {
        if self.is_welcome() { return Ok(PageActionResult::unhandled()); }
        match action {
            ResolvedAction::Keybind(KeybindAction::Save) => self.try_login().map(Into::into),
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                self.clear();
                Ok(PageActionResult::app(AppAction::HideDialog))
            }
            _ => Ok(PageActionResult::unhandled()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = LoginButton::from_index(index) else {
            return Ok(PageActionResult::unhandled());
        };
        if self.is_welcome() && !matches!(button, LoginButton::Retry | LoginButton::Connections) {
            return Ok(PageActionResult::unhandled());
        }

        match button {
            LoginButton::Login => self.try_login().map(Into::into),
            LoginButton::SshKey | LoginButton::Return if !self.connection.ready() => Ok(PageActionResult::app(self.connection_required())),
            LoginButton::SshKey => Ok(PageActionResult::app(AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::SshLogin))),
            LoginButton::Connections => Ok(PageActionResult::app(AppAction::Navigate(crate::buffer::AppView::Connections))),
            LoginButton::Return => Ok(PageActionResult::app(AppAction::LoginSecondary)),
            LoginButton::Retry => { self.connection.retry(); Ok(PageActionResult::none()) }
        }
    }
}

impl Focusable for LoginFormState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        if self.is_welcome() {
            return PageFocusBuilder::new()
                .button(LoginButton::Retry.index())
                .button(LoginButton::Connections.index())
                .build();
        }
        // vec![
        //     FocusTarget::CanvasField(0), // Canvas as ONE target (placeholder index)
        //     FocusTarget::Button("login".into()),
        //     FocusTarget::Button("return".into()),
        // ]

        PageFocusBuilder::new()
            .canvas_fields(3)
            .button(LoginButton::Login.index())
            .button(LoginButton::SshKey.index())
            .button(LoginButton::Connections.index())
            .button(LoginButton::Retry.index())
            .button(LoginButton::Return.index())
            .build()
    }
}

impl LoginFormState {
    fn connection_required(&self) -> AppAction {
        AppAction::ShowDialog {
            title: "Server connection needed".into(),
            message: "Choose a server with Change server, or retry the current connection before signing in.".into(),
            buttons: vec![crate::tr!("common-ok")],
            purpose: DialogPurpose::LoginFailed,
        }
    }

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

        if !self.connection.ready() { return Ok(Some(self.connection_required())); }
        Ok(Some(AppAction::TriggerLogin { username, password, remember }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection_management::login::Status;

    #[test]
    fn welcome_exposes_only_connection_controls() {
        let mut page = LoginFormState::welcome();
        assert_eq!(page.focus_targets(), vec![
            FocusTarget::Button(LoginButton::Retry.index()),
            FocusTarget::Button(LoginButton::Connections.index()),
        ]);
        for button in [LoginButton::Login, LoginButton::SshKey, LoginButton::Return] {
            assert!(page.handle_button(button.index()).unwrap().app_action.is_none());
        }
        assert!(matches!(page.handle_button(LoginButton::Connections.index()).unwrap().app_action,
            Some(AppAction::Navigate(crate::buffer::AppView::Connections))));
    }

    #[test]
    fn navigation_keeps_welcome_separate_from_optional_sign_in() {
        use crate::buffer::AppView;
        let mut router = crate::navigation::Router::new();
        router.load(&AppView::Welcome);
        assert_eq!(router.current_as_view(), AppView::Welcome);
        assert!(matches!(&router.current, crate::navigation::Page::Login(page) if page.is_welcome()));
        router.load(&AppView::Login);
        assert_eq!(router.current_as_view(), AppView::Login);
        assert!(matches!(&router.current, crate::navigation::Page::Login(page) if !page.is_welcome()));
        router.load(&AppView::Intro);
        assert!(matches!(&router.current, crate::navigation::Page::Intro(_)));
    }

    #[test]
    fn sign_in_requires_a_ready_server_and_preserves_the_draft() {
        let mut page = LoginFormState::new();
        page.editor.data_provider_mut().username = "alice".into();
        page.editor.data_provider_mut().set_field_value(1, "password".into());
        page.connection.status = Status::Unavailable;
        assert!(matches!(page.try_login().unwrap(), Some(AppAction::ShowDialog { .. })));
        assert_eq!(page.editor.data_provider().username, "alice");
        assert_eq!(page.editor.data_provider().password, "password");
        page.connection.status = Status::Ready;
        assert!(matches!(page.try_login().unwrap(), Some(AppAction::TriggerLogin { username, password, .. })
            if username == "alice" && password == "password"));
    }

    #[test]
    fn change_server_is_available_before_sign_in_and_ssh_waits_for_connection() {
        let mut page = LoginFormState::new();
        assert!(matches!(page.handle_button(LoginButton::Connections.index()).unwrap().app_action,
            Some(AppAction::Navigate(crate::buffer::AppView::Connections))));
        assert!(matches!(page.handle_button(LoginButton::SshKey.index()).unwrap().app_action,
            Some(AppAction::ShowDialog { .. })));
        page.connection.status = Status::Ready;
        assert!(matches!(page.handle_button(LoginButton::SshKey.index()).unwrap().app_action,
            Some(AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::SshLogin))));
    }
}
