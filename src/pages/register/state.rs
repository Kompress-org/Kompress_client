// src/pages/register/state.rs

use crate::buffer::AppView;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::ClientPageSpec;
use crate::focus_manager::FORM_EDITOR;
use crate::focus_manager::FocusTarget;
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::pages::register::suggestions::{
    phone_country_suggestions_sync, timezone_suggestions_sync,
};
use crate::state::app::state::AppState;
use tui_pages::canvas::{AppMode, DataProvider, FormEditor};
use tui_pages::define_buttons;

define_buttons!(RegisterButton { Register, Return });

/// Represents the state of the Registration form UI
#[derive(Debug, Clone)]
pub struct RegisterState {
    pub username: String,
    pub email: String,
    pub password: String,
    pub password_confirmation: String,
    pub timezone: String,
    pub phone_country: String,
    pub error_message: Option<String>,
    pub has_unsaved_changes: bool,
    pub app_mode: tui_pages::canvas::AppMode,
}

impl Default for RegisterState {
    fn default() -> Self {
        Self {
            username: String::new(),
            email: String::new(),
            password: String::new(),
            password_confirmation: String::new(),
            timezone: String::new(),
            phone_country: String::new(),
            error_message: None,
            has_unsaved_changes: false,
            app_mode: tui_pages::canvas::AppMode::Ins,
        }
    }
}

impl RegisterState {
    pub fn new() -> Self {
        Self {
            app_mode: tui_pages::canvas::AppMode::Ins,
            ..Default::default()
        }
    }

    pub fn get_current_input(&self, field_index: usize) -> &str {
        match field_index {
            0 => &self.username,
            1 => &self.email,
            2 => &self.password,
            3 => &self.password_confirmation,
            4 => &self.timezone,
            5 => &self.phone_country,
            _ => "",
        }
    }

    pub fn get_current_input_mut(&mut self, index: usize) -> &mut String {
        match index {
            0 => &mut self.username,
            1 => &mut self.email,
            2 => &mut self.password,
            3 => &mut self.password_confirmation,
            4 => &mut self.timezone,
            5 => &mut self.phone_country,
            _ => panic!("Invalid current_field index in RegisterState"),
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

impl DataProvider for RegisterState {
    fn field_count(&self) -> usize {
        6
    }

    fn field_name(&self, index: usize) -> &str {
        // Locale is fixed at startup, so the localized labels are computed once
        // and stored for the program lifetime (the trait requires `&str`).
        static LABELS: std::sync::OnceLock<[String; 6]> = std::sync::OnceLock::new();
        let labels = LABELS.get_or_init(|| {
            [
                crate::tr!("field-username"),
                crate::tr!("field-email"),
                crate::tr!("field-password-optional"),
                crate::tr!("field-confirm-password"),
                crate::tr!("field-timezone"),
                crate::tr!("field-phone-country"),
            ]
        });
        match index {
            0..=5 => labels[index].as_str(),
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.username,
            1 => &self.email,
            2 => &self.password,
            3 => &self.password_confirmation,
            4 => &self.timezone,
            5 => &self.phone_country,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.username = value,
            1 => self.email = value,
            2 => self.password = value,
            3 => self.password_confirmation = value,
            4 => self.timezone = value,
            5 => self.phone_country = value,
            _ => {}
        }
        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        matches!(field_index, 4..=5)
    }

    fn suggestion_trigger(&self, field_index: usize) -> tui_pages::canvas::SuggestionTrigger {
        if matches!(field_index, 4..=5) {
            tui_pages::canvas::SuggestionTrigger::WhenFieldStarts
        } else {
            tui_pages::canvas::SuggestionTrigger::None
        }
    }

    fn fetch_suggestions_sync(
        &self,
        field_index: usize,
        query: &str,
    ) -> Vec<tui_pages::canvas::SuggestionItem> {
        match field_index {
            4 => timezone_suggestions_sync(query),
            5 => phone_country_suggestions_sync(query),
            _ => Vec::new(),
        }
    }
}

/// Wrapper that owns both the raw register state and its editor
#[derive(Debug, Default)]
pub struct RegisterFormState {
    pub state: RegisterState,
    pub editor: FormEditor<RegisterState>,
}

impl crate::pages::widgets::PageCanvasWidgets for RegisterFormState {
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

impl RegisterFormState {
    /// Sync the editor's data provider back into our state
    pub fn sync_from_editor(&mut self) {
        // The FormEditor holds the authoritative data
        let dp = self.editor.data_provider();
        self.state = dp.clone(); // because RegisterState: Clone
    }

    pub fn new() -> Self {
        let state = RegisterState::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }

    // Delegates to RegisterState
    pub fn username(&self) -> &str {
        &self.state.username
    }
    pub fn username_mut(&mut self) -> &mut String {
        &mut self.state.username
    }

    pub fn email(&self) -> &str {
        &self.state.email
    }
    pub fn email_mut(&mut self) -> &mut String {
        &mut self.state.email
    }

    pub fn password(&self) -> &str {
        &self.state.password
    }
    pub fn password_mut(&mut self) -> &mut String {
        &mut self.state.password
    }

    pub fn password_confirmation(&self) -> &str {
        &self.state.password_confirmation
    }
    pub fn password_confirmation_mut(&mut self) -> &mut String {
        &mut self.state.password_confirmation
    }

    pub fn timezone(&self) -> &str {
        &self.state.timezone
    }

    pub fn phone_country(&self) -> &str {
        &self.state.phone_country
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
        self.state.email.clear();
        self.state.password.clear();
        self.state.password_confirmation.clear();
        self.state.timezone.clear();
        self.state.phone_country.clear();
        self.state.error_message = None;
        self.state.has_unsaved_changes = false;
    }

    pub fn try_register(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        let username = self.username().trim().to_string();
        let email = self.email().trim().to_string();
        let password = self.password().trim().to_string();
        let password_confirmation = self.password_confirmation().trim().to_string();
        let timezone = self.timezone().trim().to_string();
        let phone_country = self.state.phone_country.trim().to_ascii_uppercase();

        Ok(Some(AppAction::TriggerRegister {
            username,
            email,
            password,
            password_confirmation,
            timezone,
            phone_country,
        }))
    }

    // Delegates to cursor/input
    pub fn get_current_input(&self) -> &str {
        self.state.get_current_input(self.editor.current_field())
    }
    pub fn get_current_input_mut(&mut self) -> &mut String {
        self.state
            .get_current_input_mut(self.editor.current_field())
    }

    // === Delegates to FormEditor ===
    pub fn mode(&self) -> tui_pages::canvas::AppMode {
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

    pub fn handle_key_event_from_bind(&mut self, action: &str, _app_state: &mut AppState) -> bool {
        match action {
            "save" => {
                tracing::info!("Register form handled 'save'");
                true
            }
            "revert" => {
                tracing::info!("Register form handled 'revert'");
                true
            }
            _ => false,
        }
    }
}

impl ActionHandler for RegisterFormState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save) => {
                tracing::info!("Register form save via ActionHandler");
                Ok(crate::executor::handler::app(
                    AppAction::ReplaceCurrentBuffer(AppView::Intro),
                ))
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                self.clear();
                Ok(crate::executor::handler::app(
                    AppAction::ReplaceCurrentBuffer(AppView::Intro),
                ))
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                // If suggestions are active, apply the selected suggestion
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                    return Ok(PageOutcome::none());
                }
                Ok(PageOutcome::none())
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::Register(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            RegisterButton::Register => {
                tracing::info!("Register button pressed");
                self.try_register()
                    .map(crate::executor::handler::from_action)
            }
            RegisterButton::Return => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(AppView::Auth),
            )),
        }
    }
}

impl RegisterFormState {
    // fn focus_targets(&self) -> Vec<FocusTarget> {
    //     vec![
    //         FocusTarget::CanvasField(0),  // username
    //         FocusTarget::CanvasField(1),  // email
    //         FocusTarget::CanvasField(2),  // password
    //         FocusTarget::CanvasField(3),  // password confirmation
    //         FocusTarget::CanvasField(4),  // role
    //         FocusTarget::Button(crate::focus_manager::Control::Button("register".into())),
    //         FocusTarget::Button(crate::focus_manager::Control::Button("return".into())),
    //     ]
    // }
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        ClientPageSpec::new()
            .target(FocusTarget::Component(FORM_EDITOR))
            .button(
                RegisterButton::Register.into(),
                ResolvedAction::Activate(RegisterButton::Register.into()),
            )
            .button(
                RegisterButton::Return.into(),
                ResolvedAction::Activate(RegisterButton::Return.into()),
            )
    }
}
