use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusQuery, FocusTarget, Focusable};
use crate::pages::add_validation::data::AddValidationState;
use crate::pages::add_validation::logic::{
    build_field_validation, format_preview_text, load_state_from_field_validation,
};
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, FormEditor};
use common::proto::komp_ac::table_validation::FieldValidation;
use ratatui::widgets::ListState;

define_buttons!(AddValidationButton { Save, Cancel });

pub const ADD_VALIDATION_COLUMNS_SECTION: usize = 0;

#[derive(Debug)]
pub struct AddValidationPageState {
    pub state: AddValidationState,
    pub editor: FormEditor<AddValidationState>,
    pub column_list_state: ListState,
}

impl Default for AddValidationPageState {
    fn default() -> Self {
        let state = AddValidationState::default();
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            column_list_state: ListState::default(),
        }
    }
}

impl AddValidationPageState {
    pub fn new(
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    ) -> Self {
        let state = AddValidationState {
            profile_name,
            selected_table_id: Some(table_id),
            selected_table_name: Some(table_name),
            target_column,
            ..AddValidationState::default()
        };
        let editor = FormEditor::new(state.clone());
        let mut page = Self {
            state,
            editor,
            column_list_state: ListState::default(),
        };
        page.sync_column_selection_from_target();
        page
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
    }

    pub fn preview_text(&self) -> String {
        format_preview_text(self.editor.data_provider())
    }

    pub fn selected_column_validation(&self) -> Option<&FieldValidation> {
        self.state
            .table_validations
            .iter()
            .find(|validation| validation.data_key == self.state.target_column)
    }

    pub fn set_table_context(
        &mut self,
        columns: Vec<String>,
        validations: Vec<FieldValidation>,
    ) -> Option<String> {
        self.state.loaded_table_context_id = self.state.selected_table_id;
        self.state.table_columns = columns;
        self.state.table_validations = validations;

        if self.state.target_column.trim().is_empty() {
            self.state.target_column = self
                .state
                .table_columns
                .first()
                .cloned()
                .unwrap_or_default();
        } else if !self
            .state
            .table_columns
            .iter()
            .any(|column| column == &self.state.target_column)
        {
            self.state.target_column = self
                .state
                .table_columns
                .first()
                .cloned()
                .unwrap_or_default();
        }

        self.sync_column_selection_from_target();
        self.load_selected_column_validation()
    }

    pub fn needs_table_context_fetch(&self) -> bool {
        let Some(table_id) = self.state.selected_table_id else {
            return false;
        };

        self.state.loaded_table_context_id != Some(table_id)
    }

    pub fn select_column(&mut self, index: usize) -> Option<String> {
        let Some(column) = self.state.table_columns.get(index).cloned() else {
            return None;
        };

        if self.state.target_column == column {
            self.column_list_state.select(Some(index));
            return None;
        }

        self.state.target_column = column;
        self.column_list_state.select(Some(index));
        self.load_selected_column_validation()
    }

    pub fn sync_from_focus_query(&mut self, focus_query: &FocusQuery) {
        let Some(FocusTarget::SectionItem { section, item }) = &focus_query.current else {
            return;
        };

        if *section != ADD_VALIDATION_COLUMNS_SECTION {
            return;
        }

        if *item >= self.state.table_columns.len() {
            self.column_list_state.select(None);
            return;
        }

        let column = self.state.table_columns[*item].clone();
        if self.state.target_column == column {
            self.column_list_state.select(Some(*item));
            return;
        }

        let _ = self.select_column(*item);
    }

    fn sync_column_selection_from_target(&mut self) {
        let selected = self
            .state
            .table_columns
            .iter()
            .position(|column| column == &self.state.target_column);
        self.column_list_state.select(selected);
    }

    fn load_selected_column_validation(&mut self) -> Option<String> {
        let validation = self
            .state
            .table_validations
            .iter()
            .find(|validation| validation.data_key == self.state.target_column)
            .cloned();
        self.sync_editor_from_state();
        self.set_loaded_validation(validation)
    }

    pub fn set_loaded_validation(
        &mut self,
        validation: Option<common::proto::komp_ac::table_validation::FieldValidation>,
    ) -> Option<String> {
        self.sync_from_editor();
        self.state.load_warning = None;

        if let Some(validation) = validation {
            let warning = load_state_from_field_validation(&mut self.state, &validation);
            self.sync_editor_from_state();
            warning
        } else {
            self.state.reset_builder_fields();
            self.state.load_warning = None;
            self.state.has_unsaved_changes = false;
            self.sync_editor_from_state();
            None
        }
    }

    fn validate_for_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();

        if self.state.selected_table_id.is_none() {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: "Cannot save: No target table selected".to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.state.target_column.trim().is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: "Cannot save: Target column is not selected".to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if let Err(error) = build_field_validation(&self.state) {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: error.to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidation {
            draft: self.state.clone(),
        }))
    }
}

impl ActionHandler for AddValidationPageState {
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
                    if *section == ADD_VALIDATION_COLUMNS_SECTION
                        && !self.state.table_columns.is_empty()
                    {
                        return Ok(PageActionResult::focus(
                            crate::focus_manager::FocusIntent::EnterSection {
                                item_count: self.state.table_columns.len(),
                            },
                        ));
                    }
                } else if let FocusTarget::SectionItem { section, item } = focus {
                    if *section == ADD_VALIDATION_COLUMNS_SECTION {
                        let warning = self.select_column(*item);
                        if let Some(warning) = warning {
                            self.state.load_warning = Some(warning);
                            self.sync_editor_from_state();
                        }
                    }
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddValidationButton::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            AddValidationButton::Save => self.validate_for_save().map(Into::into),
            AddValidationButton::Cancel => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Admin,
            ))),
        }
    }
}

impl Focusable for AddValidationPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(ADD_VALIDATION_COLUMNS_SECTION)
            .canvas_fields(AddValidationState::INPUT_FIELD_COUNT)
            .button(AddValidationButton::Save.index())
            .button(AddValidationButton::Cancel.index())
            .build()
    }
}
