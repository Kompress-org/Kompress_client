use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::pages::admin_panel::add_logic::data::AddLogicState;
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, CanvasAction, FormEditor, TextAreaState};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use std::fmt;

define_buttons!(AddLogicButton { Save, Cancel });

const SCRIPT_PREVIEW_FIELD_INDEX: usize = AddLogicState::INPUT_FIELD_COUNT;

pub struct AddLogicPageState {
    pub state: AddLogicState,
    pub editor: FormEditor<AddLogicState>,
    pub script_editor: TextAreaState,
    pub script_editor_fullscreen: bool,
}

impl Default for AddLogicPageState {
    fn default() -> Self {
        let state = AddLogicState::default();
        let editor = FormEditor::new(state.clone());
        let script_editor = Self::build_script_editor(&state.script_content);
        Self {
            state,
            editor,
            script_editor,
            script_editor_fullscreen: false,
        }
    }
}

impl AddLogicPageState {
    pub fn new(profile_name: String, table_id: i64, table_name: String) -> Self {
        let state = AddLogicState {
            profile_name,
            selected_table_id: Some(table_id),
            selected_table_name: Some(table_name),
            ..AddLogicState::default()
        };
        let editor = FormEditor::new(state.clone());
        let script_editor = Self::build_script_editor(&state.script_content);
        Self {
            state,
            editor,
            script_editor,
            script_editor_fullscreen: false,
        }
    }

    fn build_script_editor(script_content: &str) -> TextAreaState {
        let mut editor = TextAreaState::from_text(script_content.to_string());
        editor.set_placeholder("Write Steel script...");
        editor.use_wrap();
        editor.set_wrap_indent_cols(4);
        editor
    }

    fn script_key_event(code: KeyCode) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::empty(),
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        }
    }

    pub fn sync_from_editor(&mut self) {
        self.state = self.editor.data_provider().clone();
        self.sync_script_content();
    }

    pub fn sync_editor_from_state(&mut self) {
        *self.editor.data_provider_mut() = self.state.clone();
        self.script_editor
            .set_text(self.state.script_content.clone());
    }

    fn sync_script_content(&mut self) {
        self.state.script_content = self.script_editor.text();
    }

    fn mark_script_changed(&mut self) {
        self.sync_script_content();
        self.state.has_unsaved_changes = true;
    }

    pub fn input_mode(&self, focus: Option<&FocusTarget>) -> AppMode {
        match focus {
            Some(FocusTarget::CanvasField(field)) if *field == SCRIPT_PREVIEW_FIELD_INDEX => {
                if self.script_editor_fullscreen {
                    AppMode::Edit
                } else {
                    AppMode::ReadOnly
                }
            }
            Some(FocusTarget::CanvasField(_)) => self.editor.mode(),
            _ => AppMode::ReadOnly,
        }
    }

    pub fn is_script_preview_focus(&self, focus: Option<&FocusTarget>) -> bool {
        matches!(focus, Some(FocusTarget::CanvasField(field)) if *field == SCRIPT_PREVIEW_FIELD_INDEX)
    }

    pub fn preview_focus_target(&self) -> FocusTarget {
        FocusTarget::CanvasField(SCRIPT_PREVIEW_FIELD_INDEX)
    }

    pub fn previous_canvas_focus_before_preview(&self) -> FocusTarget {
        FocusTarget::CanvasField(SCRIPT_PREVIEW_FIELD_INDEX.saturating_sub(1))
    }

    pub fn handle_editor_boundary(
        &self,
        boundary: canvas::integration::focus_handoff::BoundaryExit,
    ) -> FocusIntent {
        match boundary {
            canvas::integration::focus_handoff::BoundaryExit::Top => {
                FocusIntent::ExitCanvasBackward
            }
            canvas::integration::focus_handoff::BoundaryExit::Bottom => {
                FocusIntent::Set(self.preview_focus_target())
            }
        }
    }

    pub fn handle_preview_navigation(&self, action: &CanvasAction) -> Option<FocusIntent> {
        if self.script_editor_fullscreen {
            return None;
        }

        match action {
            CanvasAction::MoveUp | CanvasAction::PrevField | CanvasAction::MoveLeft => Some(
                FocusIntent::Set(self.previous_canvas_focus_before_preview()),
            ),
            CanvasAction::MoveDown | CanvasAction::NextField | CanvasAction::MoveRight => {
                Some(FocusIntent::ExitCanvasForward)
            }
            _ => None,
        }
    }

    pub fn profile_name(&self) -> &str {
        &self.state.profile_name
    }

    pub fn selected_table_name(&self) -> Option<&String> {
        self.state.selected_table_name.as_ref()
    }

    pub fn is_script_editor_active(&self) -> bool {
        self.script_editor_fullscreen
    }

    pub fn enter_script_editor(&mut self) {
        self.script_editor.enter_edit_mode();
        self.script_editor_fullscreen = true;
    }

    pub fn enter_script_editor_and_handle_key(&mut self, key_event: KeyEvent) -> bool {
        self.enter_script_editor();
        self.handle_script_key_event(key_event)
    }

    pub fn exit_script_editor(&mut self) {
        let _ = self.script_editor.exit_edit_mode();
        self.sync_script_content();
        self.script_editor_fullscreen = false;
    }

    pub fn handle_key_event(
        &mut self,
        key_event: crossterm::event::KeyEvent,
    ) -> canvas::keymap::KeyEventOutcome {
        let in_target_col_field = self.editor.current_field() == 1;
        let in_edit_mode = self.editor.mode() == canvas::AppMode::Edit;

        if in_target_col_field && in_edit_mode {
            match key_event.code {
                KeyCode::Tab => {
                    if !self.editor.is_suggestions_active() {
                        if self.editor.trigger_suggestions().is_some() {
                            let query = self.editor.current_text();
                            let items = self.state.column_suggestions_sync(query);
                            self.editor.apply_suggestions(items);
                        }
                    } else {
                        self.editor.suggestions_next();
                    }
                    return canvas::keymap::KeyEventOutcome::Consumed(None);
                }
                KeyCode::BackTab => {
                    if self.editor.is_suggestions_active() {
                        self.editor.suggestions_prev();
                        return canvas::keymap::KeyEventOutcome::Consumed(None);
                    }
                }
                KeyCode::Enter => {
                    if self.editor.is_suggestions_active() {
                        let _ = self.editor.apply_suggestion();
                        return canvas::keymap::KeyEventOutcome::Consumed(None);
                    }
                }
                KeyCode::Esc => {
                    if self.editor.is_suggestions_active() {
                        self.editor.dismiss_suggestions();
                        return canvas::keymap::KeyEventOutcome::Consumed(None);
                    }
                }
                KeyCode::Char(_) => {
                    let outcome = self.editor.handle_key_event(key_event);
                    if self.editor.is_suggestions_active()
                        && self.editor.trigger_suggestions().is_some()
                    {
                        let query = self.editor.current_text();
                        let items = self.state.column_suggestions_sync(query);
                        self.editor.apply_suggestions(items);
                    }
                    return outcome;
                }
                KeyCode::Backspace | KeyCode::Delete => {
                    let outcome = self.editor.handle_key_event(key_event);
                    if self.editor.is_suggestions_active()
                        && self.editor.trigger_suggestions().is_some()
                    {
                        let query = self.editor.current_text();
                        let items = self.state.column_suggestions_sync(query);
                        self.editor.apply_suggestions(items);
                    }
                    return outcome;
                }
                _ => {}
            }
        }

        self.editor.handle_key_event(key_event)
    }

    pub fn handle_script_key_event(&mut self, key_event: KeyEvent) -> bool {
        if !self.script_editor_fullscreen {
            return false;
        }

        if key_event.code == KeyCode::Esc {
            self.exit_script_editor();
            return true;
        }

        let before = self.script_editor.text();
        self.script_editor.input(key_event);
        if self.script_editor.text() != before {
            self.mark_script_changed();
        }

        true
    }

    pub fn handle_script_canvas_action(&mut self, action: &CanvasAction) -> Option<FocusIntent> {
        if !self.script_editor_fullscreen {
            if matches!(
                action,
                CanvasAction::EnterEditMode
                    | CanvasAction::EnterEditModeAfter
                    | CanvasAction::SelectSuggestion
            ) {
                self.enter_script_editor();
                return None;
            }
            return self.handle_preview_navigation(action);
        }

        let before = self.script_editor.text();
        match action {
            CanvasAction::InsertChar(c) => {
                self.script_editor
                    .input(Self::script_key_event(KeyCode::Char(*c)));
            }
            CanvasAction::DeleteBackward => self.script_editor.backspace(),
            CanvasAction::DeleteForward => self.script_editor.delete_forward_or_join(),
            CanvasAction::MoveLeft => {
                let _ = self.script_editor.move_left();
            }
            CanvasAction::MoveRight => {
                let _ = self.script_editor.move_right();
            }
            CanvasAction::MoveUp => {
                let _ = self.script_editor.move_up();
            }
            CanvasAction::MoveDown => {
                let _ = self.script_editor.move_down();
            }
            CanvasAction::MoveLineStart => self.script_editor.move_line_start(),
            CanvasAction::MoveLineEnd => self.script_editor.move_line_end(),
            CanvasAction::MoveFirstLine => {
                let _ = self.script_editor.move_first_line();
            }
            CanvasAction::MoveLastLine => {
                let _ = self.script_editor.move_last_line();
            }
            CanvasAction::MoveWordNext => self.script_editor.move_word_next(),
            CanvasAction::MoveWordPrev => self.script_editor.move_word_prev(),
            CanvasAction::MoveWordEnd => self.script_editor.move_word_end(),
            CanvasAction::MoveWordEndPrev => self.script_editor.move_word_end_prev(),
            CanvasAction::MoveBigWordNext => self.script_editor.move_big_word_next(),
            CanvasAction::MoveBigWordPrev => self.script_editor.move_big_word_prev(),
            CanvasAction::MoveBigWordEnd => self.script_editor.move_big_word_end(),
            CanvasAction::MoveBigWordEndPrev => self.script_editor.move_big_word_end_prev(),
            CanvasAction::OpenLineBelow => {
                self.script_editor.move_line_end();
                self.script_editor.insert_newline();
            }
            CanvasAction::OpenLineAbove => {
                self.script_editor.move_line_start();
                self.script_editor.insert_newline();
                let _ = self.script_editor.move_up();
            }
            CanvasAction::NextField => {
                self.script_editor
                    .input(Self::script_key_event(KeyCode::Tab));
            }
            CanvasAction::SelectSuggestion => {
                self.script_editor
                    .input(Self::script_key_event(KeyCode::Enter));
            }
            CanvasAction::ExitEditMode | CanvasAction::ExitSuggestions => {
                self.exit_script_editor();
                return None;
            }
            _ => return None,
        }

        if self.script_editor.text() != before {
            self.mark_script_changed();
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

        if self.state.logic_name_input.trim().is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: "Cannot save: Logic name is empty".to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.state.target_column_input.trim().is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: "Cannot save: Target column is empty".to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        self.sync_script_content();
        let script_content = self.state.script_content.clone();
        if script_content.trim().is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: "Cannot save: Script content is empty".to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveLogic {
            draft: self.state.clone(),
        }))
    }
}

impl fmt::Debug for AddLogicPageState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddLogicPageState")
            .field("state", &self.state)
            .field("editor", &self.editor)
            .field("script_editor_fullscreen", &self.script_editor_fullscreen)
            .field("script_editor_mode", &self.script_editor.mode())
            .finish()
    }
}

impl ActionHandler for AddLogicPageState {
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
                    return Ok(PageActionResult::none());
                }

                if self.is_script_preview_focus(Some(focus)) {
                    self.enter_script_editor();
                }
                Ok(PageActionResult::none())
            }
            ResolvedAction::Canvas(CanvasAction::SuggestionDown) => {
                if !self.editor.is_suggestions_active() {
                    if self.editor.trigger_suggestions().is_some() {
                        let query = self.editor.current_text();
                        let items = self.state.column_suggestions_sync(query);
                        self.editor.apply_suggestions(items);
                    }
                } else {
                    self.editor.suggestions_next();
                }
                Ok(PageActionResult::none())
            }
            ResolvedAction::Canvas(CanvasAction::SuggestionUp) => {
                if self.editor.is_suggestions_active() {
                    self.editor.suggestions_prev();
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddLogicButton::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            AddLogicButton::Save => self.validate_for_save().map(Into::into),
            AddLogicButton::Cancel => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Admin,
            ))),
        }
    }
}

impl Focusable for AddLogicPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(AddLogicState::INPUT_FIELD_COUNT + 1)
            .button(AddLogicButton::Save.index())
            .button(AddLogicButton::Cancel.index())
            .build()
    }
}
