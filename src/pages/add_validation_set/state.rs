use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusQuery, FocusTarget, Focusable};
use crate::pages::add_validation_set::data::AddValidationSetState;
use crate::pages::add_validation_set::logic::{
    build_current_rule_item, format_set_preview_text, SaveValidationSetDraft,
};
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, DataProvider, FormEditor};
use ratatui::widgets::ListState;

define_buttons!(AddValidationSetButton {
    NewSet,
    SaveSet,
    AddGlobalRule,
    PrivateRule,
    GlobalRule,
    Cancel
});

pub const ADD_VALIDATION_SET_SETS_SECTION: usize = 0;
pub const ADD_VALIDATION_SET_GLOBAL_RULES_SECTION: usize = 1;

#[derive(Debug)]
pub struct AddValidationSetPageState {
    pub state: AddValidationSetState,
    pub editor: FormEditor<AddValidationSetState>,
    pub set_list_state: ListState,
    pub rule_list_state: ListState,
}

impl Default for AddValidationSetPageState {
    fn default() -> Self {
        let state = AddValidationSetState::default();
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            set_list_state: ListState::default(),
            rule_list_state: ListState::default(),
        }
    }
}

impl AddValidationSetPageState {
    pub fn new(profile_name: String) -> Self {
        let state = AddValidationSetState {
            profile_name,
            ..AddValidationSetState::default()
        };
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            set_list_state: ListState::default(),
            rule_list_state: ListState::default(),
        }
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

    pub fn sync_from_focus_query(&mut self, focus_query: &FocusQuery) {
        let Some(FocusTarget::SectionItem { section, item }) = &focus_query.current else {
            return;
        };

        match *section {
            ADD_VALIDATION_SET_SETS_SECTION => {
                if *item < self.state.validation_sets.len() {
                    self.set_list_state.select(Some(*item));
                    self.state.select_existing_set(*item);
                    self.sync_editor_from_state();
                }
            }
            ADD_VALIDATION_SET_GLOBAL_RULES_SECTION => {
                if *item < self.state.reusable_rules.len() {
                    self.rule_list_state.select(Some(*item));
                    self.state.select_global_rule_for_item(*item);
                    self.sync_editor_from_state();
                }
            }
            _ => {}
        }
    }

    pub fn preview_text(&self) -> String {
        format_set_preview_text(self.editor.data_provider())
    }

    pub fn set_library_loaded(&mut self) {
        if self.state.validation_sets.is_empty() {
            self.set_list_state.select(None);
        } else if self
            .set_list_state
            .selected()
            .is_some_and(|index| index >= self.state.validation_sets.len())
        {
            self.set_list_state.select(None);
        }

        if self.state.reusable_rules.is_empty() {
            self.rule_list_state.select(None);
        } else if self
            .rule_list_state
            .selected()
            .is_some_and(|index| index >= self.state.reusable_rules.len())
        {
            self.rule_list_state.select(None);
        }
    }

    fn validate_for_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();

        if let Err(error) = SaveValidationSetDraft::try_from(&self.state) {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: error.to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidationSet {
            draft: self.state.clone(),
        }))
    }

    fn append_current_rule_item(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        self.state.source_input = "global".to_string();

        let item = match build_current_rule_item(&self.state, self.state.rule_items.len()) {
            Ok(item) => item,
            Err(error) => {
                return Ok(Some(AppAction::ShowDialog {
                    title: "Add Rule Error".to_string(),
                    message: error.to_string(),
                    buttons: vec!["OK".to_string()],
                    purpose: DialogPurpose::LoginFailed,
                }));
            }
        };

        self.state.append_rule_item(item);
        self.sync_editor_from_state();
        Ok(None)
    }

    fn start_new_set(&mut self) {
        self.state.start_new_set();
        self.set_list_state.select(None);
        self.sync_editor_from_state();
    }

    fn open_private_rule(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        Ok(Some(AppAction::OpenAddValidationRuleForSet {
            draft: self.state.clone(),
        }))
    }
}

impl ActionHandler for AddValidationSetPageState {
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
            ResolvedAction::Keybind(KeybindAction::Revert) => Ok(PageActionResult::app(
                AppAction::Navigate(crate::buffer::AppView::Admin),
            )),
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select)) => {
                if self.editor.is_suggestions_active() {
                    let _ = self.editor.apply_suggestion();
                } else if let FocusTarget::Section(section) = focus {
                    let item_count = match *section {
                        ADD_VALIDATION_SET_SETS_SECTION => self.state.validation_sets.len(),
                        ADD_VALIDATION_SET_GLOBAL_RULES_SECTION => self.state.reusable_rules.len(),
                        _ => 0,
                    };
                    if item_count > 0 {
                        return Ok(PageActionResult::focus(
                            crate::focus_manager::FocusIntent::EnterSection { item_count },
                        ));
                    }
                } else if let FocusTarget::SectionItem { section, item } = focus {
                    match *section {
                        ADD_VALIDATION_SET_SETS_SECTION => {
                            if *item < self.state.validation_sets.len() {
                                self.set_list_state.select(Some(*item));
                                self.state.select_existing_set(*item);
                                self.sync_editor_from_state();
                            }
                        }
                        ADD_VALIDATION_SET_GLOBAL_RULES_SECTION => {
                            if *item < self.state.reusable_rules.len() {
                                self.rule_list_state.select(Some(*item));
                                self.state.select_global_rule_for_item(*item);
                                self.sync_editor_from_state();
                            }
                        }
                        _ => {}
                    }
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
            AddValidationSetButton::NewSet => {
                self.start_new_set();
                Ok(PageActionResult::none())
            }
            AddValidationSetButton::SaveSet => self.validate_for_save().map(Into::into),
            AddValidationSetButton::AddGlobalRule => {
                self.append_current_rule_item().map(Into::into)
            }
            AddValidationSetButton::PrivateRule => self.open_private_rule().map(Into::into),
            AddValidationSetButton::GlobalRule => Ok(PageActionResult::app(
                AppAction::OpenAddValidationRule {
                    profile_name: self.state.profile_name.clone(),
                    set_local: false,
                    return_to_set: true,
                },
            )),
            AddValidationSetButton::Cancel => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Admin,
            ))),
        }
    }
}

impl Focusable for AddValidationSetPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(ADD_VALIDATION_SET_SETS_SECTION)
            .section(ADD_VALIDATION_SET_GLOBAL_RULES_SECTION)
            .canvas_fields(self.editor.data_provider().field_count())
            .button(AddValidationSetButton::NewSet.index())
            .button(AddValidationSetButton::SaveSet.index())
            .button(AddValidationSetButton::AddGlobalRule.index())
            .button(AddValidationSetButton::PrivateRule.index())
            .button(AddValidationSetButton::GlobalRule.index())
            .button(AddValidationSetButton::Cancel.index())
            .build()
    }
}
