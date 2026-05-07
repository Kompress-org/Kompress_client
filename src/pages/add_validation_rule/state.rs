use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusTarget, Focusable, PageFocusBuilder};
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::pages::add_validation_rule::logic::{
    build_inline_rule_item, format_rule_preview_text, SaveValidationRuleDraft,
};
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, FormEditor};

define_buttons!(AddValidationRuleButton {
    Save,
    Guide,
    Cancel
});

#[derive(Debug)]
pub struct AddValidationRulePageState {
    pub state: AddValidationRuleState,
    pub editor: FormEditor<AddValidationRuleState>,
}

impl Default for AddValidationRulePageState {
    fn default() -> Self {
        let state = AddValidationRuleState::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }
}

impl AddValidationRulePageState {
    pub fn new(profile_name: String, set_local: bool) -> Self {
        let state = AddValidationRuleState::new(profile_name, set_local);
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

        if self.state.set_local {
            if let Err(error) = build_inline_rule_item(&self.state, 0) {
                return Ok(Some(AppAction::ShowDialog {
                    title: "Save Error".to_string(),
                    message: error.to_string(),
                    buttons: vec!["OK".to_string()],
                    purpose: DialogPurpose::LoginFailed,
                }));
            }

            return Ok(Some(AppAction::ReturnInlineValidationRuleToSet {
                draft: self.state.clone(),
            }));
        }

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

    fn cancel_action(&self) -> AppAction {
        if self.state.set_local {
            AppAction::Navigate(crate::buffer::AppView::AddValidationSet {
                profile_name: self.state.profile_name.clone(),
            })
        } else {
            AppAction::Navigate(crate::buffer::AppView::AddValidationSet {
                profile_name: self.state.profile_name.clone(),
            })
        }
    }
}

impl ActionHandler for AddValidationRulePageState {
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
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(PageActionResult::app(self.cancel_action()))
            }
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
        let Some(button) = AddValidationRuleButton::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            AddValidationRuleButton::Save => self.validate_for_save().map(Into::into),
            AddValidationRuleButton::Guide => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::AddValidationRulePicker {
                    profile_name: self.state.profile_name.clone(),
                },
            ))),
            AddValidationRuleButton::Cancel => Ok(PageActionResult::app(self.cancel_action())),
        }
    }
}

impl Focusable for AddValidationRulePageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(AddValidationRuleState::INPUT_FIELD_COUNT)
            .button(AddValidationRuleButton::Save.index())
            .button(AddValidationRuleButton::Guide.index())
            .button(AddValidationRuleButton::Cancel.index())
            .build()
    }
}
