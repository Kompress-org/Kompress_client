use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusTarget, Focusable};
use crate::pages::add_validation_set::data::AddValidationSetState;
use crate::pages::add_validation_set::logic::{
    format_rule_preview_text, SaveValidationRuleDraft,
};
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, FormEditor};

define_buttons!(AddValidationSetButton {
    Save,
    AddRule,
    Cancel
});

#[derive(Debug)]
pub struct AddValidationSetPageState {
    pub state: AddValidationSetState,
    pub editor: FormEditor<AddValidationSetState>,
}

impl Default for AddValidationSetPageState {
    fn default() -> Self {
        let state = AddValidationSetState::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }
}

impl AddValidationSetPageState {
    pub fn new(profile_name: String) -> Self {
        let state = AddValidationSetState {
            profile_name,
            ..AddValidationSetState::default()
        };
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }

    pub fn sync_from_editor(&mut self) {
        self.state = self.editor.data_provider().clone();
    }

    pub fn sync_editor_from_state(&mut self) {
        *self.editor.data_provider_mut() = self.state.clone();
    }

    pub fn handle_key_event(
        &mut self,
        key_event: crossterm::event::KeyEvent,
    ) -> canvas::keymap::KeyEventOutcome {
        self.editor.handle_key_event(key_event)
    }

    pub fn mode(&self) -> AppMode {
        self.editor.mode()
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
        self.state.validation.has_unsaved_changes = changed;
    }

    pub fn preview_text(&self) -> String {
        format_rule_preview_text(self.editor.data_provider())
    }

    fn validate_for_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();

        if let Err(error) = SaveValidationRuleDraft::try_from(&self.state) {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: error.to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidationRule {
            draft: self.state.clone(),
        }))
    }
}

impl ActionHandler for AddValidationSetPageState {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.validate_for_save().map(Into::into)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => Ok(PageActionResult::app(
                AppAction::Navigate(crate::buffer::AppView::Admin),
            )),
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select)) => {
                if self.editor.is_suggestions_active() {
                    let _ = self.editor.apply_suggestion();
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddValidationSetButton::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            AddValidationSetButton::Save => self.validate_for_save().map(Into::into),
            AddValidationSetButton::AddRule => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::AddValidationRulePicker {
                    profile_name: self.state.profile_name.clone(),
                },
            ))),
            AddValidationSetButton::Cancel => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Admin,
            ))),
        }
    }
}

impl Focusable for AddValidationSetPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(AddValidationSetState::INPUT_FIELD_COUNT)
            .button(AddValidationSetButton::Save.index())
            .button(AddValidationSetButton::AddRule.index())
            .button(AddValidationSetButton::Cancel.index())
            .build()
    }
}
