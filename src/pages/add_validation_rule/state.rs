use crate::dialog::state::DialogData;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::pages::add_validation_rule::logic::{
    SaveValidationRuleDraft, build_inline_rule_item, format_rule_preview_text,
};
use crate::pages::add_validation_rule_picker::data::AddValidationRulePickerState;
use crate::ui::handlers::context::DialogPurpose;
use tui_pages::canvas::{AppMode, CanvasAction, DataProvider, FormEditor};
use tui_pages::define_buttons;

define_buttons!(AddValidationRuleButton {
    SaveInline,
    SaveGlobal,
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

impl crate::pages::widgets::PageCanvasWidgets for AddValidationRulePageState {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a crate::state::app::state::AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut crate::state::app::state::AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
    }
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
    ) -> tui_pages::canvas::KeyEventOutcome {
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

    fn validate_for_inline_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();

        if let Err(error) = build_inline_rule_item(&self.state, 0) {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: error.to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::ReturnInlineValidationRuleToSet {
            draft: self.state.clone(),
        }))
    }

    fn validate_for_global_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();

        if let Err(error) = SaveValidationRuleDraft::try_from(&self.state) {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: error.to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidationRule {
            draft: self.state.clone(),
        }))
    }

    fn validate_for_primary_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        if self.state.set_local {
            self.validate_for_inline_save()
        } else {
            self.validate_for_global_save()
        }
    }

    pub fn visible_buttons(&self) -> Vec<AddValidationRuleButton> {
        let mut buttons = Vec::new();
        if self.state.set_local {
            buttons.push(AddValidationRuleButton::SaveInline);
        }
        buttons.push(AddValidationRuleButton::SaveGlobal);
        buttons.push(AddValidationRuleButton::Cancel);
        buttons
    }

    pub fn button_label(button: AddValidationRuleButton) -> String {
        match button {
            AddValidationRuleButton::SaveInline => crate::tr!("validation-rule-btn-save-inline"),
            AddValidationRuleButton::SaveGlobal => crate::tr!("validation-rule-btn-save-global"),
            AddValidationRuleButton::Cancel => crate::tr!("common-cancel"),
        }
    }

    fn cancel_action(&self) -> AppAction {
        AppAction::CloseCurrentBuffer
    }

    fn selected_rule_has_user_progress(&self) -> bool {
        let draft = self.editor.data_provider();
        draft.has_unsaved_changes || draft.validation.has_unsaved_changes
    }

    fn reset_selected_rule_draft(&mut self) {
        self.state = AddValidationRuleState::new(
            self.state.profile_name.clone(),
            self.state.set_local,
            self.state.return_to_set,
        );
        self.state
            .set_visual_kind(self.guide.selected_rule().visual_kind);
        Self::clear_builder_inputs(&mut self.state);
        self.set_has_unsaved_changes(false);
        self.sync_editor_from_state();
    }

    pub fn discard_selected_rule_and_return_to_picker(&mut self) -> FocusIntent {
        let _ = self.editor.execute(CanvasAction::ExitEditMode);
        self.reset_selected_rule_draft();
        self.rule_type_confirmed = false;
        crate::focus_manager::register_page_and_enter_section(
            self.focus_targets(),
            ADD_RULE_GUIDE_SECTION,
            self.guide.rule_count(),
            self.guide.selected_rule_index,
        )
    }

    pub fn request_return_to_rule_type_picker(&mut self) -> FocusIntent {
        if !self.selected_rule_has_user_progress() {
            return self.discard_selected_rule_and_return_to_picker();
        }

        crate::focus_manager::show_dialog(DialogData {
            title: crate::tr!("dialog-discard-rule-title"),
            message: crate::tr!("dialog-discard-rule-message"),
            buttons: vec![crate::tr!("common-discard"), crate::tr!("common-cancel")],
            purpose: Some(DialogPurpose::DiscardValidationRuleDraft),
            is_loading: false,
        })
    }

    fn confirm_rule_type(&mut self) -> FocusIntent {
        self.apply_selected_guide_template();
        let _ = self.editor.execute(CanvasAction::MoveFirstLine);
        self.set_has_unsaved_changes(false);
        self.sync_editor_from_state();
        self.rule_type_confirmed = true;
        crate::focus_manager::register_page(self.focus_targets())
    }

    fn apply_selected_guide_template(&mut self) {
        self.sync_from_editor();
        let rule = self.guide.selected_rule();
        self.state.set_visual_kind(rule.visual_kind);
        self.state.validation.reset_builder_fields();
        Self::clear_builder_inputs(&mut self.state);
        self.sync_editor_from_state();
    }

    fn clear_builder_inputs(state: &mut AddValidationRuleState) {
        state.rule_name_input.clear();
        state.description_input.clear();
        state.validation.preset_input.clear();
        state.validation.required_input.clear();
        state.validation.min_length_input.clear();
        state.validation.max_length_input.clear();
        state.validation.count_mode_input.clear();
        state.validation.character_rule_input.clear();
        state.validation.rule_scope_input.clear();
        state.validation.rule_start_input.clear();
        state.validation.rule_end_input.clear();
        state.validation.rule_value_input.clear();
        state.validation.allowed_values_input.clear();
        state.validation.allow_empty_input.clear();
        state.validation.case_insensitive_input.clear();
        state.validation.mask_pattern_input.clear();
        state.validation.mask_input_char_input.clear();
        state.validation.mask_storage_input.clear();
        state.validation.external_validation_input.clear();
    }
}

impl ActionHandler for AddValidationRulePageState {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.validate_for_primary_save().map(crate::executor::handler::from_action)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(crate::executor::handler::app(self.cancel_action()))
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Exit) => {
                if self.rule_type_confirmed {
                    Ok(crate::executor::handler::focus(
                        self.request_return_to_rule_type_picker(),
                    ))
                } else {
                    Ok(PageOutcome::none())
                }
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                } else if let FocusTarget::SectionItem {
                    section: ADD_RULE_GUIDE_SECTION,
                    item,
                } = focus
                {
                    self.guide.select_rule(*item);
                    return Ok(crate::executor::handler::focus(self.confirm_rule_type()));
                } else if matches!(focus, FocusTarget::Section(section) if section == &ADD_RULE_GUIDE_SECTION)
                    && self.guide.rule_count() > 0
                {
                    return Ok(crate::executor::handler::focus(
                        crate::focus_manager::FocusIntent::EnterSection {
                            item_count: self.guide.rule_count(),
                        },
                    ));
                }
                Ok(PageOutcome::none())
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::AddValidationRule(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            AddValidationRuleButton::SaveInline => self.validate_for_inline_save().map(crate::executor::handler::from_action),
            AddValidationRuleButton::SaveGlobal => self.validate_for_global_save().map(crate::executor::handler::from_action),
            AddValidationRuleButton::Cancel => Ok(crate::executor::handler::app(self.cancel_action())),
        }
    }
}

impl Focusable for AddValidationRulePageState {
    fn section_item_count(&self, _app_state: &crate::state::app::state::AppState, section: usize) -> usize {
        match section {
            crate::pages::add_validation_rule::state::ADD_RULE_GUIDE_SECTION => {
                self.guide.rule_count()
            }
            _ => 0,
        }
    }

    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut builder = PageFocusBuilder::new();
        if self.rule_type_confirmed {
            builder = builder.canvas_fields(self.editor.data_provider().field_count());
        } else {
            builder = builder.section(ADD_RULE_GUIDE_SECTION);
        }

        for button in self.visible_buttons() {
            builder = builder.button(button.into());
        }

        builder.build()
    }
}
