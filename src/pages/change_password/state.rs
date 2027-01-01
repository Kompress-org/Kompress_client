// src/pages/change_password/state.rs

use crate::buffer::AppView;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::ClientPageSpec;
use crate::focus_manager::FORM_EDITOR;
use crate::focus_manager::FocusTarget;
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::state::app::state::AppState;
use crate::ui::DialogPurpose;
use common::password::MAX_PASSWORD_BYTES;
use tui_pages::canvas::FormEditor;
use tui_pages::canvas::{AppMode, DataProvider};
use tui_pages::define_buttons;

define_buttons!(ChangePasswordButton { Submit, Return });

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordOperation {
    ChangeOwn,
    ResetUser,
}

#[derive(Debug, Clone)]
pub struct ChangePasswordState {
    pub operation: PasswordOperation,
    pub target_username: String,
    pub current_password: String,
    pub new_password: String,
    pub new_password_confirmation: String,
    password_displays: [String; 3],
    pub error_message: Option<String>,
    pub has_unsaved_changes: bool,
    pub app_mode: AppMode,
}

impl Default for ChangePasswordState {
    fn default() -> Self {
        Self::for_operation(PasswordOperation::ChangeOwn)
    }
}

impl ChangePasswordState {
    fn for_operation(operation: PasswordOperation) -> Self {
        Self {
            operation,
            target_username: String::new(),
            current_password: String::new(),
            new_password: String::new(),
            new_password_confirmation: String::new(),
            password_displays: std::array::from_fn(|_| String::new()),
            error_message: None,
            has_unsaved_changes: false,
            app_mode: tui_pages::canvas::AppMode::Ins,
        }
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn new_reset() -> Self {
        Self::for_operation(PasswordOperation::ResetUser)
    }

    fn mask(value: &str) -> String {
        "•".repeat(value.chars().count())
    }
}

impl DataProvider for ChangePasswordState {
    fn field_count(&self) -> usize {
        3
    }

    fn field_name(&self, index: usize) -> &str {
        static CHANGE_LABELS: std::sync::OnceLock<[String; 3]> = std::sync::OnceLock::new();
        static RESET_LABELS: std::sync::OnceLock<[String; 3]> = std::sync::OnceLock::new();
        let labels = match self.operation {
            PasswordOperation::ChangeOwn => CHANGE_LABELS.get_or_init(|| {
                [
                    crate::tr!("field-current-password"),
                    crate::tr!("field-new-password"),
                    crate::tr!("field-confirm-new-password"),
                ]
            }),
            PasswordOperation::ResetUser => RESET_LABELS.get_or_init(|| {
                [
                    crate::tr!("field-username"),
                    crate::tr!("field-new-password"),
                    crate::tr!("field-confirm-new-password"),
                ]
            }),
        };
        labels.get(index).map_or("", String::as_str)
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 if self.operation == PasswordOperation::ResetUser => &self.target_username,
            0 => &self.current_password,
            1 => &self.new_password,
            2 => &self.new_password_confirmation,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 if self.operation == PasswordOperation::ResetUser => self.target_username = value,
            0 => {
                self.password_displays[0] = Self::mask(&value);
                self.current_password = value;
            }
            1 => {
                self.password_displays[1] = Self::mask(&value);
                self.new_password = value;
            }
            2 => {
                self.password_displays[2] = Self::mask(&value);
                self.new_password_confirmation = value;
            }
            _ => {}
        }
        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        false
    }

    fn display_value(&self, index: usize) -> Option<&str> {
        match index {
            0 if self.operation == PasswordOperation::ResetUser => None,
            0..=2 => Some(self.password_displays[index].as_str()),
            _ => None,
        }
    }
}

/// Password form with editor-owned state.
#[derive(Debug, Default)]
pub struct ChangePasswordFormState {
    pub editor: FormEditor<ChangePasswordState>,
}

impl crate::pages::widgets::PageCanvasWidgets for ChangePasswordFormState {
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

impl ChangePasswordFormState {
    pub fn new() -> Self {
        Self {
            editor: FormEditor::new(ChangePasswordState::default()),
        }
    }

    pub fn new_reset() -> Self {
        Self {
            editor: FormEditor::new(ChangePasswordState::new_reset()),
        }
    }

    pub fn state(&self) -> &ChangePasswordState {
        self.editor.data_provider()
    }

    pub fn state_mut(&mut self) -> &mut ChangePasswordState {
        self.editor.data_provider_mut()
    }

    pub fn operation(&self) -> PasswordOperation {
        self.state().operation
    }

    pub fn app_view(&self) -> AppView {
        match self.operation() {
            PasswordOperation::ChangeOwn => AppView::ChangePassword,
            PasswordOperation::ResetUser => AppView::ResetPassword,
        }
    }

    pub fn current_password(&self) -> &str {
        &self.state().current_password
    }

    pub fn current_password_mut(&mut self) -> &mut String {
        &mut self.state_mut().current_password
    }

    pub fn new_password(&self) -> &str {
        &self.state().new_password
    }

    pub fn new_password_mut(&mut self) -> &mut String {
        &mut self.state_mut().new_password
    }

    pub fn new_password_confirmation(&self) -> &str {
        &self.state().new_password_confirmation
    }

    pub fn new_password_confirmation_mut(&mut self) -> &mut String {
        &mut self.state_mut().new_password_confirmation
    }

    pub fn error_message(&self) -> Option<&String> {
        self.state().error_message.as_ref()
    }

    pub fn set_error_message(&mut self, message: Option<String>) {
        self.state_mut().error_message = message;
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.state().has_unsaved_changes
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state_mut().has_unsaved_changes = changed;
    }

    pub fn current_mode(&self) -> AppMode {
        self.state().app_mode
    }

    pub fn clear(&mut self) {
        self.clear_with_error(None);
    }

    pub fn clear_with_error(&mut self, error_message: Option<String>) {
        let mut state = match self.operation() {
            PasswordOperation::ChangeOwn => ChangePasswordState::new(),
            PasswordOperation::ResetUser => ChangePasswordState::new_reset(),
        };
        state.error_message = error_message;
        self.editor = FormEditor::new(state);
    }

    pub fn try_change_password(&mut self) -> anyhow::Result<Option<AppAction>> {
        let current_password = self.current_password().to_string();
        let new_password = self.new_password().to_string();
        let new_password_confirmation = self.new_password_confirmation().to_string();

        if new_password.is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-password-error-title"),
                message: crate::tr!("error-new-password-empty"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::ChangePasswordFailed,
            }));
        }
        if new_password != new_password_confirmation {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-password-error-title"),
                message: crate::tr!("error-password-mismatch"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::ChangePasswordFailed,
            }));
        }
        if new_password.len() > MAX_PASSWORD_BYTES {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-password-error-title"),
                message: crate::tr!("error-password-too-long", "limit" => MAX_PASSWORD_BYTES.to_string()),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::ChangePasswordFailed,
            }));
        }

        Ok(Some(match self.operation() {
            PasswordOperation::ChangeOwn => AppAction::TriggerChangePassword {
                current_password,
                new_password,
                new_password_confirmation,
            },
            PasswordOperation::ResetUser => {
                let username = self.state().target_username.trim().to_string();
                if username.is_empty() {
                    return Ok(Some(AppAction::ShowDialog {
                        title: crate::tr!("dialog-password-error-title"),
                        message: crate::tr!("error-reset-username-empty"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: DialogPurpose::ChangePasswordFailed,
                    }));
                }
                AppAction::TriggerResetUserPassword {
                    username,
                    new_password,
                    new_password_confirmation,
                }
            }
        }))
    }
}

impl ActionHandler for ChangePasswordFormState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save) => self
                .try_change_password()
                .map(crate::executor::handler::from_action),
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
        let crate::focus_manager::PageButton::ChangePassword(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            ChangePasswordButton::Submit => self
                .try_change_password()
                .map(crate::executor::handler::from_action),
            ChangePasswordButton::Return => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(AppView::Auth),
            )),
        }
    }
}

impl ChangePasswordFormState {
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        ClientPageSpec::new()
            .target(FocusTarget::Component(FORM_EDITOR))
            .button(
                ChangePasswordButton::Submit.into(),
                ResolvedAction::Activate(ChangePasswordButton::Submit.into()),
            )
            .button(
                ChangePasswordButton::Return.into(),
                ResolvedAction::Activate(ChangePasswordButton::Return.into()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_fields_expose_only_masked_display_values() {
        let mut state = ChangePasswordState::new();
        state.set_field_value(0, "current".to_string());
        state.set_field_value(1, "new secret".to_string());
        state.set_field_value(2, "new secret".to_string());

        assert_eq!(state.field_value(0), "current");
        assert_eq!(state.display_value(0), Some("•••••••"));
        assert_eq!(state.display_value(1), Some("••••••••••"));
        assert_eq!(state.display_value(2), Some("••••••••••"));
    }

    #[test]
    fn clearing_replaces_the_authoritative_editor_data() {
        let mut page = ChangePasswordFormState::new();
        page.state_mut()
            .set_field_value(0, "current".to_string());
        page.state_mut()
            .set_field_value(1, "new secret".to_string());

        page.clear_with_error(Some("refused".to_string()));

        assert_eq!(page.state().field_value(0), "");
        assert_eq!(page.state().field_value(1), "");
        assert_eq!(page.error_message().map(String::as_str), Some("refused"));
    }

    #[test]
    fn reset_mode_builds_the_reset_action() {
        let mut page = ChangePasswordFormState::new_reset();
        page.state_mut()
            .set_field_value(0, "jana".to_string());
        page.state_mut()
            .set_field_value(1, "replacement".to_string());
        page.state_mut()
            .set_field_value(2, "replacement".to_string());

        assert!(matches!(
            page.try_change_password().unwrap(),
            Some(AppAction::TriggerResetUserPassword {
                username,
                new_password,
                new_password_confirmation,
            }) if username == "jana"
                && new_password == "replacement"
                && new_password_confirmation == "replacement"
        ));
    }

    #[test]
    fn a_new_password_over_the_byte_limit_is_not_sent() {
        for mut page in [
            ChangePasswordFormState::new(),
            ChangePasswordFormState::new_reset(),
        ] {
            page.state_mut()
                .set_field_value(0, "jana".to_string());
            // 36 characters each, 71 and 72 bytes.
            for (password, sent) in [("č".repeat(35) + "a", true), ("č".repeat(36), false)] {
                page.state_mut()
                    .set_field_value(1, password.clone());
                page.state_mut().set_field_value(2, password);
                let action = page.try_change_password().unwrap();
                assert_eq!(!matches!(action, Some(AppAction::ShowDialog { .. })), sent);
            }
        }
    }
}
