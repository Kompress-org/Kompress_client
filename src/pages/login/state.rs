// src/pages/login/state.rs

use crate::buffer::AppView;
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

define_buttons!(LoginButton { Login, Return });

#[derive(Debug, Clone)]
pub struct LoginState {
    pub username: String,
    pub password: String,
    pub error_message: Option<String>,
    pub has_unsaved_changes: bool,
    pub login_request_pending: bool,
    pub app_mode: AppMode,
}

impl Default for LoginState {
    fn default() -> Self {
        Self {
            username: String::new(),
            password: String::new(),
            error_message: None,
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
        2
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            0 => "Username/Email",
            1 => "Password",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.username,
            1 => &self.password,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.username = value,
            1 => self.password = value,
            _ => {}
        }
        self.has_unsaved_changes = true;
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
        id: usize,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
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

    pub fn error_message(&self) -> Option<&String> {
        self.state.error_message.as_ref()
    }

    pub fn set_error_message(&mut self, msg: Option<String>) {
        self.state.error_message = msg;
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
        self.state.error_message = None;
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

        match button {
            LoginButton::Login => self.try_login().map(Into::into),
            LoginButton::Return => Ok(PageActionResult::app(AppAction::ReplaceCurrentBuffer(
                AppView::Auth,
            ))),
        }
    }
}

impl Focusable for LoginFormState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        // vec![
        //     FocusTarget::CanvasField(0), // Canvas as ONE target (placeholder index)
        //     FocusTarget::Button("login".into()),
        //     FocusTarget::Button("return".into()),
        // ]

        PageFocusBuilder::new()
            .canvas_fields(2)
            .button(LoginButton::Login.index())
            .button(LoginButton::Return.index())
            .build()
    }
}

impl LoginFormState {
    /// Shared login logic for both Save keybind and Login button
    fn try_login(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        let username = self.username().trim().to_string();
        let password = self.password().trim().to_string();

        if username.is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-login-error-title"),
                message: crate::tr!("error-username-empty"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerLogin { username, password }))
    }
}
