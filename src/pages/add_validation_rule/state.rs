use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable, PageFocusBuilder};
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::pages::add_validation_rule::logic::{
    build_inline_rule_item, format_rule_preview_text, SaveValidationRuleDraft,
};
use crate::pages::add_validation_rule_picker::data::{
    AddValidationRulePickerState, RuleVisualKind,
};
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, DataProvider, FormEditor};

define_buttons!(AddValidationRuleButton {
    Save,
    Cancel
});

pub const ADD_RULE_GUIDE_SECTION: usize = 0;

#[derive(Debug)]
pub struct AddValidationRulePageState {
    pub state: AddValidationRuleState,
    pub editor: FormEditor<AddValidationRuleState>,
    pub guide: AddValidationRulePickerState,
    pub rule_type_confirmed: bool,
}

impl Default for AddValidationRulePageState {
    fn default() -> Self {
        let state = AddValidationRuleState::default();
        let editor = FormEditor::new(state.clone());
        let guide = AddValidationRulePickerState::new(state.profile_name.clone());
        Self {
            state,
            editor,
            guide,
            rule_type_confirmed: false,
        }
    }
}

impl AddValidationRulePageState {
    pub fn new(profile_name: String, set_local: bool, return_to_set: bool) -> Self {
        let state = AddValidationRuleState::new(profile_name, set_local, return_to_set);
        let editor = FormEditor::new(state.clone());
        let guide = AddValidationRulePickerState::new(state.profile_name.clone());
        Self {
            state,
            editor,
            guide,
            rule_type_confirmed: false,
        }
    }

    pub fn sync_from_editor(&mut self) {
        self.state = self.editor.data_provider().clone();
    }

    pub fn sync_editor_from_state(&mut self) {
        *self.editor.data_provider_mut() = self.state.clone();
    }

    pub fn sync_from_focus_query(&mut self, focus_query: &crate::focus_manager::FocusQuery) {
        if self.rule_type_confirmed {
            return;
        }

        let Some(FocusTarget::SectionItem { section, item }) = &focus_query.current else {
            return;
        };

        if *section != ADD_RULE_GUIDE_SECTION || *item == self.guide.selected_rule_index {
            return;
        }

        self.guide.select_rule(*item);
        self.apply_selected_guide_template();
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
        AppAction::CloseCurrentBuffer
    }

    fn confirm_rule_type(&mut self) -> FocusIntent {
        self.apply_selected_guide_template();
        self.rule_type_confirmed = true;
        FocusIntent::RegisterPage(self.focus_targets())
    }

    fn apply_selected_guide_template(&mut self) {
        self.sync_from_editor();
        let rule = self.guide.selected_rule();
        self.state.set_visual_kind(rule.visual_kind);

        match rule.visual_kind {
            RuleVisualKind::Required => {
                self.state.validation.reset_builder_fields();
                self.state.validation.required_input = "yes".to_string();
                self.state.validation.min_length_input = "1".to_string();
            }
            RuleVisualKind::Length => {
                self.state.validation.reset_builder_fields();
                self.state.validation.min_length_input = "1".to_string();
                self.state.validation.max_length_input = "10".to_string();
            }
            RuleVisualKind::Character => {
                self.state.validation.reset_builder_fields();
                self.state.validation.character_rule_input = "numeric".to_string();
            }
            RuleVisualKind::AllowedValues => {
                self.state.validation.apply_preset_by_name("enum_list");
            }
            RuleVisualKind::Mask => {
                self.state.validation.apply_preset_by_name("phone_us");
            }
            RuleVisualKind::Formatter => {
                self.state.validation.reset_builder_fields();
                self.state.validation.formatter_type_input = "PhoneFormatter".to_string();
            }
            RuleVisualKind::External => {
                self.state.validation.reset_builder_fields();
                self.state.validation.external_validation_input = "yes".to_string();
            }
        }

        if self.state.rule_name_input.trim().is_empty() {
            self.state.rule_name_input = rule
                .name
                .trim()
                .to_lowercase()
                .replace(' ', "-")
                .replace('/', "-");
        }
        if self.state.description_input.trim().is_empty() {
            self.state.description_input = rule.summary.to_string();
        }
        self.state.has_unsaved_changes = true;
        self.state.validation.has_unsaved_changes = true;
        self.sync_editor_from_state();
    }
}

impl ActionHandler for AddValidationRulePageState {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &FocusTarget,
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
                } else if let FocusTarget::SectionItem {
                    section: ADD_RULE_GUIDE_SECTION,
                    item,
                } = focus
                {
                    self.guide.select_rule(*item);
                    return Ok(PageActionResult::focus(self.confirm_rule_type()));
                } else if matches!(focus, FocusTarget::Section(section) if section == &ADD_RULE_GUIDE_SECTION)
                    && self.guide.rule_count() > 0
                {
                    return Ok(PageActionResult::focus(
                        crate::focus_manager::FocusIntent::EnterSection {
                            item_count: self.guide.rule_count(),
                        },
                    ));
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
            AddValidationRuleButton::Cancel => Ok(PageActionResult::app(self.cancel_action())),
        }
    }
}

impl Focusable for AddValidationRulePageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut builder = PageFocusBuilder::new();
        if self.rule_type_confirmed {
            builder = builder.canvas_fields(self.editor.data_provider().field_count());
        } else {
            builder = builder.section(ADD_RULE_GUIDE_SECTION);
        }

        builder
            .button(AddValidationRuleButton::Save.index())
            .button(AddValidationRuleButton::Cancel.index())
            .build()
    }
}
