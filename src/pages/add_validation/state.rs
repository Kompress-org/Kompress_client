use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::pages::add_validation::data::AddValidationState;
use crate::pages::add_validation::logic::empty_validation_template;
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, CanvasAction, TextAreaProvider, TextAreaState};
use crossterm::event::{KeyCode, KeyEvent};
use std::fmt;

define_buttons!(AddValidationButton { Save, Cancel });

const VALIDATION_EDITOR_FIELD_INDEX: usize = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddValidationSection {
    ValidationPreview,
}

pub struct AddValidationPageState {
    pub state: AddValidationState,
    pub validation_editor: TextAreaState<TextAreaProvider>,
    pub validation_editor_fullscreen: bool,
}

impl Default for AddValidationPageState {
    fn default() -> Self {
        let state = AddValidationState::default();
        let validation_editor = Self::build_validation_editor(&state);
        Self {
            state,
            validation_editor,
            validation_editor_fullscreen: false,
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
        let validation_editor = Self::build_validation_editor(&state);
        Self {
            state,
            validation_editor,
            validation_editor_fullscreen: false,
        }
    }

    fn build_validation_editor(state: &AddValidationState) -> TextAreaState<TextAreaProvider> {
        let mut editor = TextAreaState::from_text(state.validation_content.clone());
        editor.set_placeholder(empty_validation_template(&state.target_column));
        editor.use_wrap();
        editor.set_wrap_indent_cols(2);
        editor
    }

    pub fn sync_from_editor(&mut self) {
        self.state.validation_content = self.validation_editor.text();
    }

    pub fn sync_editor_from_state(&mut self) {
        self.validation_editor
            .set_text(self.state.validation_content.clone());
        self.validation_editor
            .set_placeholder(empty_validation_template(&self.state.target_column));
    }

    fn mark_validation_changed(&mut self) {
        self.sync_from_editor();
        self.state.has_unsaved_changes = true;
    }

    pub fn set_loaded_validation_content(&mut self, validation_content: String) {
        self.state.validation_content = validation_content;
        self.state.has_unsaved_changes = false;
        self.sync_editor_from_state();
    }

    pub fn input_mode(&self, focus: Option<&FocusTarget>) -> AppMode {
        match focus {
            Some(FocusTarget::InternalCanvasField(field))
                if *field == VALIDATION_EDITOR_FIELD_INDEX && self.validation_editor_fullscreen =>
            {
                self.validation_editor.mode()
            }
            _ => AppMode::ReadOnly,
        }
    }

    pub fn is_validation_preview_section_focus(&self, focus: Option<&FocusTarget>) -> bool {
        matches!(
            focus,
            Some(FocusTarget::Section(section))
                if *section == AddValidationSection::ValidationPreview as usize
        )
    }

    pub fn is_validation_editor_focus(&self, focus: Option<&FocusTarget>) -> bool {
        matches!(
            focus,
            Some(FocusTarget::InternalCanvasField(field))
                if *field == VALIDATION_EDITOR_FIELD_INDEX
        )
    }

    pub fn preview_focus_target(&self) -> FocusTarget {
        FocusTarget::Section(AddValidationSection::ValidationPreview as usize)
    }

    pub fn validation_editor_focus_target(&self) -> FocusTarget {
        FocusTarget::InternalCanvasField(VALIDATION_EDITOR_FIELD_INDEX)
    }

    pub fn enter_validation_editor(&mut self) {
        let _ = self.validation_editor.exit_edit_mode();
        self.validation_editor_fullscreen = true;
    }

    pub fn enter_validation_insert_mode(&mut self) {
        self.validation_editor.enter_edit_mode();
    }

    pub fn enter_validation_append_mode(&mut self) {
        self.validation_editor.enter_append_mode();
    }

    pub fn exit_validation_editor(&mut self) {
        let _ = self.validation_editor.exit_edit_mode();
        self.sync_from_editor();
        self.validation_editor_fullscreen = false;
    }

    pub fn handle_validation_key_event(&mut self, key_event: KeyEvent) -> Option<FocusIntent> {
        if !self.validation_editor_fullscreen {
            return None;
        }

        if key_event.code == KeyCode::Esc {
            if self.validation_editor.mode() == AppMode::Edit {
                let _ = self.validation_editor.exit_edit_mode();
            } else {
                self.exit_validation_editor();
                return Some(FocusIntent::Set(self.preview_focus_target()));
            }
            return None;
        }

        if self.validation_editor.mode() != AppMode::Edit {
            return None;
        }

        let before = self.validation_editor.text();
        self.validation_editor.input(key_event);
        if self.validation_editor.text() != before {
            self.mark_validation_changed();
        }

        None
    }

    pub fn handle_validation_canvas_action(&mut self, action: &CanvasAction) -> Option<FocusIntent> {
        if !self.validation_editor_fullscreen {
            return None;
        }

        match action {
            CanvasAction::EnterEditMode => {
                self.enter_validation_insert_mode();
                return None;
            }
            CanvasAction::EnterEditModeAfter => {
                self.enter_validation_append_mode();
                return None;
            }
            CanvasAction::ExitEditMode | CanvasAction::ExitSuggestions => {
                if self.validation_editor.mode() == AppMode::Edit {
                    let _ = self.validation_editor.exit_edit_mode();
                } else {
                    self.exit_validation_editor();
                    return Some(FocusIntent::Set(self.preview_focus_target()));
                }
                return None;
            }
            _ => {}
        }

        let before = self.validation_editor.text();
        let _ = canvas::integration::focus_handoff::execute_action_for_host_with_options(
            &mut self.validation_editor,
            action.clone(),
            false,
        );
        if self.validation_editor.text() != before {
            self.mark_validation_changed();
        }

        None
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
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

        if self.state.validation_content.trim().is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: "Cannot save: Validation JSON is empty".to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidation {
            draft: self.state.clone(),
        }))
    }
}

impl fmt::Debug for AddValidationPageState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddValidationPageState")
            .field("state", &self.state)
            .field("validation_editor_fullscreen", &self.validation_editor_fullscreen)
            .field("validation_editor_mode", &self.validation_editor.mode())
            .finish()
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
                if self.is_validation_preview_section_focus(Some(focus)) {
                    self.enter_validation_editor();
                    return Ok(PageActionResult::focus(FocusIntent::Set(
                        self.validation_editor_focus_target(),
                    )));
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
            .section(AddValidationSection::ValidationPreview as usize)
            .button(AddValidationButton::Save.index())
            .button(AddValidationButton::Cancel.index())
            .internal_canvas_field(VALIDATION_EDITOR_FIELD_INDEX)
            .build()
    }
}
