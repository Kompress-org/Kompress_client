use anyhow::{Result, ensure};
use crate::{buffer::AppView, executor::{action::AppAction, handler::{ActionHandler, PageActionResult}},
    focus_manager::{Focusable, FocusTarget, PageFocusBuilder}, state::app::state::AppState};
use tui_pages::{define_buttons, canvas::{DataProvider, FormEditor, SuggestionItem, SuggestionTrigger}};
use komp_app::ssh_auth::AgentOptions;
use tokio::task::JoinHandle;
use super::logic::Outcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Login, Manage }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation { LoadAgent, LoadRegistered, Login, Register, Remove, Verify }
define_buttons!(SshButton { LoadAgent, LoadRegistered, Login, Register, Remove, Verify, Return });

#[derive(Clone)]
pub struct Fields {
    pub mode: Mode,
    pub remember_device: String,
    pub username: String, pub socket: String, pub agent_key: String,
    pub label: String, pub password: String, password_display: String,
    pub target: String, pub registered_key: String,
    pub agent_keys: Vec<(String, String)>, pub registered_keys: Vec<(String, String)>,
}
impl std::fmt::Debug for Fields {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.debug_struct("SshFields").field("mode", &self.mode).finish_non_exhaustive() }
}
impl Fields {
    pub fn new(mode: Mode) -> Self {
        Self { mode, remember_device: if crate::connection_management::default_remember() { "yes" } else { "no" }.into(), username: String::new(), socket: String::new(), agent_key: String::new(), label: String::new(), password: String::new(),
            password_display: String::new(), target: String::new(), registered_key: String::new(), agent_keys: Vec::new(), registered_keys: Vec::new() }
    }
    pub fn agent(&self) -> AgentOptions { AgentOptions { socket: (!self.socket.is_empty()).then(|| self.socket.clone()) } }
    pub fn clear_password(&mut self) { self.password.clear(); self.password_display.clear(); }
    fn slot(&self, button: crate::focus_manager::PageButton) -> usize { if self.mode == Mode::Login { if index == 3 { 7 } else { index } } else { index + 1 } }
    pub fn validate(&self, operation: Operation) -> Result<()> {
        match operation {
            Operation::Login | Operation::Register | Operation::Verify => {
                ensure!(self.agent_keys.iter().any(|(id, _)| id == &self.agent_key), "Load agent keys and choose a key from the suggestions");
                if operation == Operation::Login { ensure!(self.mode == Mode::Login && !self.username.trim().is_empty(), "Enter your ERP username or email"); }
                else if operation == Operation::Register { ensure!(self.mode == Mode::Manage && !self.label.trim().is_empty(), "Enter a key label"); }
                else { ensure!(self.mode == Mode::Manage, "Sign in before verifying a key"); }
            }
            Operation::Remove => {
                ensure!(self.mode == Mode::Manage, "Sign in before removing a key");
                ensure!(self.registered_keys.iter().any(|(id, _)| id == &self.registered_key), "Load registered keys and choose the key to remove");
            }
            Operation::LoadRegistered => ensure!(self.mode == Mode::Manage, "Sign in before managing keys"),
            Operation::LoadAgent => {},
        }
        Ok(())
    }
}
impl DataProvider for Fields {
    fn field_count(&self) -> usize { if self.mode == Mode::Login { 4 } else { 6 } }
    fn field_name(&self, button: crate::focus_manager::PageButton) -> &str {
        match self.slot(index) { 0 => "Username or email", 1 => "Agent socket (optional)", 2 => "Agent key", 3 => "Key label", 4 => "Current ERP password", 5 => "Account ID (blank = mine)", 6 => "Registered key", 7 => "Keep signed in (yes/no)", _ => "" }
    }
    fn field_value(&self, button: crate::focus_manager::PageButton) -> &str {
        match self.slot(index) { 0 => &self.username, 1 => &self.socket, 2 => &self.agent_key, 3 => &self.label, 4 => &self.password, 5 => &self.target, 6 => &self.registered_key, 7 => &self.remember_device, _ => "" }
    }
    fn set_field_value(&mut self, index: usize, value: String) {
        match self.slot(index) {
            0 => self.username = value,
            1 => { if value != self.socket { self.agent_keys.clear(); self.agent_key.clear(); } self.socket = value; },
            2 => self.agent_key = value,
            3 => self.label = value,
            4 => { self.password_display = "•".repeat(value.chars().count()); self.password = value; },
            5 => { if value != self.target { self.registered_keys.clear(); self.registered_key.clear(); } self.target = value; },
            6 => self.registered_key = value,
            7 => self.remember_device = value,
            _ => {},
        }
    }
    fn display_value(&self, button: crate::focus_manager::PageButton) -> Option<&str> { (self.slot(index) == 4).then_some(self.password_display.as_str()) }
    fn supports_suggestions(&self, button: crate::focus_manager::PageButton) -> bool { matches!(self.slot(index), 2 | 6) }
    fn suggestion_trigger(&self, button: crate::focus_manager::PageButton) -> SuggestionTrigger {
        if self.supports_suggestions(index) { SuggestionTrigger::WhenFieldStarts } else { SuggestionTrigger::None }
    }
    fn fetch_suggestions_sync(&self, index: usize, query: &str) -> Vec<SuggestionItem> {
        let choices = match self.slot(index) { 2 => &self.agent_keys, 6 => &self.registered_keys, _ => return Vec::new() };
        let query = query.to_lowercase();
        choices.iter().filter(|(id, label)| id.to_lowercase().contains(&query) || label.to_lowercase().contains(&query))
            .map(|(id, label)| SuggestionItem { value_to_store: id.clone(), display_text: label.clone() }).collect()
    }
}

pub struct SshPage {
    pub editor: FormEditor<Fields>,
    pub message: String,
    pub pending: Option<JoinHandle<Result<Outcome>>>,
    pub pending_operation: Option<Operation>,
}
impl std::fmt::Debug for SshPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.debug_struct("SshPage").field("busy", &self.pending.is_some()).finish_non_exhaustive() }
}
impl Drop for SshPage { fn drop(&mut self) { if let Some(task) = &self.pending { task.abort(); } } }
impl SshPage {
    pub fn new(mode: Mode) -> Self { Self { editor: FormEditor::new(Fields::new(mode)), message: String::new(), pending: None, pending_operation: None } }
    pub fn mode(&self) -> Mode { self.editor.data_provider().mode }
    pub fn app_view(&self) -> AppView { if self.mode() == Mode::Login { AppView::SshLogin } else { AppView::SshKeys } }
    pub fn buttons(&self) -> Vec<(SshButton, &'static str)> {
        if self.mode() == Mode::Login { vec![(SshButton::LoadAgent, "Load agent keys"), (SshButton::Login, "Sign in"), (SshButton::Return, "Return")] }
        else { vec![(SshButton::LoadAgent, "Load agent keys"), (SshButton::LoadRegistered, "Load registered keys"), (SshButton::Verify, "Verify SSH key"), (SshButton::Register, "Register key"), (SshButton::Remove, "Remove key + sessions"), (SshButton::Return, "Return")] }
    }
    pub fn replace_fields(&mut self, mut fields: Fields) { fields.clear_password(); self.editor = FormEditor::new(fields); }
}
impl Focusable for SshPage {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut builder = PageFocusBuilder::new().canvas_fields(self.editor.data_provider().field_count());
        for (button, _) in self.buttons() { builder = builder.button(button.into()); }
        builder.build()
    }
}
impl ActionHandler for SshPage {
    fn handle_action(&mut self, _state: &AppState, _focus: &FocusTarget, action: &crate::interaction::action::ResolvedAction) -> Result<PageActionResult> {
        use crate::interaction::action::{ResolvedAction, KeybindAction};
        match action {
            ResolvedAction::Keybind(KeybindAction::Revert) => self.handle_button(SshButton::Return.into()),
            ResolvedAction::Keybind(KeybindAction::Save) if self.mode() == Mode::Login => self.handle_button(SshButton::Login.into()),
            _ => Ok(PageActionResult::unhandled()),
        }
    }
    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> Result<PageActionResult> {
        if self.pending.is_some() { return Ok(PageActionResult::none()); }
        let Some((button, _)) = self.buttons().into_iter().find(|(button, _)| button == index) else { return Ok(PageActionResult::unhandled()); };
        let operation = match button {
            SshButton::LoadAgent => Operation::LoadAgent, SshButton::LoadRegistered => Operation::LoadRegistered,
            SshButton::Verify => Operation::Verify, SshButton::Login => Operation::Login, SshButton::Register => Operation::Register, SshButton::Remove => Operation::Remove,
            SshButton::Return => return Ok(PageActionResult::app(AppAction::ReplaceCurrentBuffer(if self.mode() == Mode::Login { AppView::Login } else { AppView::Auth }))),
        };
        if let Err(error) = self.editor.data_provider().validate(operation) { self.message = error.to_string(); return Ok(PageActionResult::none()); }
        Ok(PageActionResult::app(AppAction::SshAuth(operation)))
    }
}
impl crate::pages::widgets::PageCanvasWidgets for SshPage {
    fn canvas_form_editor_ref<'a>(&'a self, _: &'a AppState, _: Option<&FocusTarget>, id: usize) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }
    fn canvas_form_editor<'a>(&'a mut self, _: &'a mut AppState, _: Option<&FocusTarget>, id: usize) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        if id != 0 || self.pending.is_some() { None } else { Some(&mut self.editor) }
    }
}
