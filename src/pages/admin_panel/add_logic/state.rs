use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::pages::admin_panel::add_logic::data::{AddLogicState, ScriptEditorSuggestion};
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, CanvasAction, DataProvider, FormEditor, TextAreaState};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use std::fmt;

define_buttons!(AddLogicButton { Save, Cancel });

const SCRIPT_PREVIEW_FIELD_INDEX: usize = AddLogicState::INPUT_FIELD_COUNT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddLogicSection {
    ScriptPreview,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ScriptSuggestionKind {
    RootReference,
    ColumnName {
        table_name: String,
        reference_prefix: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ScriptSuggestionContext {
    kind: ScriptSuggestionKind,
    replace_range: (usize, usize),
    filter_text: String,
}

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
        editor.set_placeholder("Write Steel script with @column or @table.column");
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
            Some(FocusTarget::InternalCanvasField(field))
                if *field == SCRIPT_PREVIEW_FIELD_INDEX && self.script_editor_fullscreen =>
            {
                self.script_editor.mode()
            }
            Some(FocusTarget::CanvasField(_)) => self.editor.mode(),
            _ => AppMode::ReadOnly,
        }
    }

    pub fn is_script_preview_focus(&self, focus: Option<&FocusTarget>) -> bool {
        self.is_script_preview_section_focus(focus) || self.is_script_editor_focus(focus)
    }

    pub fn is_script_preview_section_focus(&self, focus: Option<&FocusTarget>) -> bool {
        matches!(
            focus,
            Some(FocusTarget::Section(section))
                if *section == AddLogicSection::ScriptPreview as usize
        )
    }

    pub fn is_script_editor_focus(&self, focus: Option<&FocusTarget>) -> bool {
        matches!(
            focus,
            Some(FocusTarget::InternalCanvasField(field))
                if *field == SCRIPT_PREVIEW_FIELD_INDEX
        )
    }

    pub fn preview_focus_target(&self) -> FocusTarget {
        FocusTarget::Section(AddLogicSection::ScriptPreview as usize)
    }

    pub fn script_editor_focus_target(&self) -> FocusTarget {
        FocusTarget::InternalCanvasField(SCRIPT_PREVIEW_FIELD_INDEX)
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
        let _ = self.script_editor.exit_edit_mode();
        self.script_editor_fullscreen = true;
        self.state.deactivate_script_editor_autocomplete();
    }

    pub fn enter_script_insert_mode(&mut self) {
        self.script_editor.enter_edit_mode();
        self.refresh_script_editor_suggestions();
    }

    pub fn enter_script_append_mode(&mut self) {
        self.script_editor.enter_append_mode();
        self.refresh_script_editor_suggestions();
    }

    pub fn exit_script_editor(&mut self) {
        let _ = self.script_editor.exit_edit_mode();
        self.sync_script_content();
        self.state.deactivate_script_editor_autocomplete();
        self.script_editor_fullscreen = false;
    }

    fn char_to_byte_idx(text: &str, char_idx: usize) -> usize {
        text.char_indices()
            .nth(char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or(text.len())
    }

    fn token_replace_range(text: &str, cursor: usize) -> (usize, usize) {
        let chars = text.chars().collect::<Vec<_>>();
        let mut start = cursor.min(chars.len());
        let mut end = cursor.min(chars.len());

        while start > 0 && Self::is_reference_char(chars[start - 1]) {
            start -= 1;
        }

        while end < chars.len() && Self::is_reference_char(chars[end]) {
            end += 1;
        }

        (start, end)
    }

    fn is_reference_char(ch: char) -> bool {
        ch.is_alphanumeric() || ch == '_' || ch == '@' || ch == '.' || ch == '[' || ch == ']'
    }

    fn build_table_prefix_suggestion(table_name: &str) -> ScriptEditorSuggestion {
        let value = format!("@{}.", table_name);
        let cursor_offset = Some(value.chars().count());

        ScriptEditorSuggestion {
            display_text: format!("Linked table: {}", value),
            value_to_store: value,
            cursor_offset,
        }
    }

    fn build_indexed_table_prefix_suggestion(table_name: &str) -> ScriptEditorSuggestion {
        let value = format!("@{}[0].", table_name);
        let cursor_offset = Some(value.chars().count());

        ScriptEditorSuggestion {
            display_text: format!("Linked table indexed: {}", value),
            value_to_store: value,
            cursor_offset,
        }
    }

    fn suggestion_matches(
        suggestion: &ScriptEditorSuggestion,
        filter_text: &str,
    ) -> bool {
        if filter_text.is_empty() {
            return true;
        }

        let needle = filter_text.to_lowercase();
        suggestion.display_text.to_lowercase().contains(&needle)
            || suggestion.value_to_store.to_lowercase().contains(&needle)
    }

    fn detect_script_suggestion_context(&self) -> Option<ScriptSuggestionContext> {
        let line = self.script_editor.current_text();
        let cursor_char = self.script_editor.cursor_position();
        let replace_range = Self::token_replace_range(line, cursor_char);
        let start_byte = Self::char_to_byte_idx(line, replace_range.0);
        let end_byte = Self::char_to_byte_idx(line, replace_range.1);
        let filter_text = line[start_byte..end_byte].to_string();

        if !filter_text.starts_with('@') {
            return None;
        }

        if let Some(reference) = filter_text.strip_prefix('@') {
            if let Some((raw_table_name, _column_prefix)) = reference.split_once('.') {
                let table_name = raw_table_name
                    .split_once('[')
                    .map(|(name, _)| name)
                    .unwrap_or(raw_table_name);
                if !table_name.is_empty() {
                    return Some(ScriptSuggestionContext {
                        kind: ScriptSuggestionKind::ColumnName {
                            table_name: table_name.to_string(),
                            reference_prefix: format!("@{}.", raw_table_name),
                        },
                        replace_range,
                        filter_text,
                    });
                }
            }
        }

        Some(ScriptSuggestionContext {
            kind: ScriptSuggestionKind::RootReference,
            replace_range,
            filter_text,
        })
    }

    fn build_column_name_suggestions(
        &mut self,
        table_name: &str,
        reference_prefix: &str,
        filter_text: &str,
    ) -> Vec<ScriptEditorSuggestion> {
        let Some(columns) = self.state.columns_for_table(table_name) else {
            self.state.script_editor_awaiting_column_autocomplete =
                Some(table_name.to_string());
            return Vec::new();
        };

        columns
            .iter()
            .flat_map(|column| {
                let base = format!("{}{}", reference_prefix, column);
                [
                    ScriptEditorSuggestion {
                        display_text: format!("Reference: {}", base),
                        value_to_store: base.clone(),
                        cursor_offset: None,
                    },
                    ScriptEditorSuggestion {
                        display_text: format!("Indexed value: {}[0]", base),
                        value_to_store: format!("{}[0]", base),
                        cursor_offset: None,
                    },
                ]
            })
            .filter(|suggestion| Self::suggestion_matches(suggestion, filter_text))
            .collect()
    }

    fn build_root_reference_suggestions(
        &self,
        filter_text: &str,
    ) -> Vec<ScriptEditorSuggestion> {
        let mut suggestions = Vec::new();

        if let Some(current_table) = self.state.selected_table_name.as_deref() {
            if let Some(columns) = self.state.columns_for_table(current_table) {
                suggestions.extend(columns.iter().map(|column| {
                    let value = format!("@{}", column);
                    ScriptEditorSuggestion {
                        display_text: format!("Same table column: {}", value),
                        value_to_store: value,
                        cursor_offset: None,
                    }
                }));
            }
        }

        for linked_table in &self.state.linked_table_names {
            suggestions.push(Self::build_table_prefix_suggestion(linked_table));
            suggestions.push(Self::build_indexed_table_prefix_suggestion(linked_table));
        }

        suggestions
            .into_iter()
            .filter(|suggestion| Self::suggestion_matches(suggestion, filter_text))
            .collect()
    }

    pub fn refresh_script_editor_suggestions(&mut self) {
        let Some(context) = self.detect_script_suggestion_context() else {
            self.state.deactivate_script_editor_autocomplete();
            return;
        };

        let suggestions = match &context.kind {
            ScriptSuggestionKind::RootReference => {
                self.build_root_reference_suggestions(&context.filter_text)
            }
            ScriptSuggestionKind::ColumnName {
                table_name,
                reference_prefix,
            } => {
                self.build_column_name_suggestions(
                    table_name,
                    reference_prefix,
                    &context.filter_text,
                )
            }
        };

        if suggestions.is_empty() {
            self.state.deactivate_script_editor_autocomplete();
            return;
        }

        self.state.set_script_editor_suggestions(
            suggestions,
            Some(context.replace_range),
            context.filter_text,
        );
    }

    fn open_or_cycle_script_suggestions(&mut self) {
        if !self.state.script_editor_autocomplete_active {
            self.refresh_script_editor_suggestions();
            return;
        }

        if self.state.script_editor_suggestions.is_empty() {
            self.refresh_script_editor_suggestions();
            return;
        }

        let current = self
            .state
            .script_editor_selected_suggestion_index
            .unwrap_or(0);
        let next = (current + 1) % self.state.script_editor_suggestions.len();
        self.state.script_editor_selected_suggestion_index = Some(next);
    }

    fn previous_script_suggestion(&mut self) {
        if !self.state.script_editor_autocomplete_active
            || self.state.script_editor_suggestions.is_empty()
        {
            return;
        }

        let current = self
            .state
            .script_editor_selected_suggestion_index
            .unwrap_or(0);
        let prev = if current == 0 {
            self.state.script_editor_suggestions.len() - 1
        } else {
            current - 1
        };
        self.state.script_editor_selected_suggestion_index = Some(prev);
    }

    fn sync_script_suggestions_after_change(&mut self) {
        self.refresh_script_editor_suggestions();
    }

    fn apply_script_suggestion(&mut self) -> bool {
        let Some(selected_index) = self.state.script_editor_selected_suggestion_index else {
            return false;
        };
        let Some(suggestion) = self.state.script_editor_suggestions.get(selected_index).cloned()
        else {
            return false;
        };
        let Some((replace_start, replace_end)) = self.state.script_editor_replace_range else {
            return false;
        };

        let line_index = self.script_editor.current_field();
        let line = self.script_editor.current_text().to_string();
        let start_byte = Self::char_to_byte_idx(&line, replace_start);
        let end_byte = Self::char_to_byte_idx(&line, replace_end);

        let mut updated_line = String::new();
        updated_line.push_str(&line[..start_byte]);
        updated_line.push_str(&suggestion.value_to_store);
        updated_line.push_str(&line[end_byte..]);

        self.script_editor
            .data_provider_mut()
            .set_field_value(line_index, updated_line);

        let cursor_offset = suggestion
            .cursor_offset
            .unwrap_or_else(|| suggestion.value_to_store.chars().count());
        self.script_editor
            .set_cursor_position(replace_start + cursor_offset);
        self.state.deactivate_script_editor_autocomplete();
        self.mark_script_changed();
        true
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

    pub fn handle_script_key_event(&mut self, key_event: KeyEvent) -> Option<FocusIntent> {
        if !self.script_editor_fullscreen {
            return None;
        }

        match key_event.code {
            KeyCode::Tab if self.script_editor.mode() == AppMode::Edit => {
                self.open_or_cycle_script_suggestions();
                return None;
            }
            KeyCode::BackTab if self.script_editor.mode() == AppMode::Edit => {
                self.previous_script_suggestion();
                return None;
            }
            KeyCode::Enter if self.state.script_editor_autocomplete_active => {
                let _ = self.apply_script_suggestion();
                return None;
            }
            KeyCode::Esc => {
                if self.state.script_editor_autocomplete_active {
                    self.state.deactivate_script_editor_autocomplete();
                } else if self.script_editor.mode() == AppMode::Edit {
                    let _ = self.script_editor.exit_edit_mode();
                } else {
                    self.exit_script_editor();
                    return Some(FocusIntent::Set(self.preview_focus_target()));
                }
                return None;
            }
            _ => {}
        }

        if self.script_editor.mode() != AppMode::Edit {
            return None;
        }

        let before = self.script_editor.text();
        self.script_editor.input(key_event);
        if self.script_editor.text() != before {
            self.mark_script_changed();
        }
        self.sync_script_suggestions_after_change();

        None
    }

    pub fn handle_script_canvas_action(&mut self, action: &CanvasAction) -> Option<FocusIntent> {
        if !self.script_editor_fullscreen {
            return None;
        }

        let before = self.script_editor.text();
        match action {
            CanvasAction::EnterEditMode => {
                self.enter_script_insert_mode();
                return None;
            }
            CanvasAction::EnterEditModeAfter => {
                self.enter_script_append_mode();
                return None;
            }
            CanvasAction::TriggerSuggestions | CanvasAction::SuggestionDown => {
                self.open_or_cycle_script_suggestions();
                return None;
            }
            CanvasAction::SuggestionUp => {
                self.previous_script_suggestion();
                return None;
            }
            CanvasAction::SelectSuggestion if self.state.script_editor_autocomplete_active => {
                let _ = self.apply_script_suggestion();
                return None;
            }
            CanvasAction::InsertChar(c) => {
                if self.script_editor.mode() != AppMode::Edit {
                    return None;
                }
                self.script_editor
                    .input(Self::script_key_event(KeyCode::Char(*c)));
            }
            CanvasAction::DeleteBackward => {
                if self.script_editor.mode() != AppMode::Edit {
                    return None;
                }
                self.script_editor.backspace();
            }
            CanvasAction::DeleteForward => {
                if self.script_editor.mode() != AppMode::Edit {
                    return None;
                }
                self.script_editor.delete_forward_or_join();
            }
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
                if self.script_editor.mode() != AppMode::Edit {
                    return None;
                }
                self.script_editor.move_line_end();
                self.script_editor.insert_newline();
            }
            CanvasAction::OpenLineAbove => {
                if self.script_editor.mode() != AppMode::Edit {
                    return None;
                }
                self.script_editor.move_line_start();
                self.script_editor.insert_newline();
                let _ = self.script_editor.move_up();
            }
            CanvasAction::ExitEditMode | CanvasAction::ExitSuggestions => {
                if self.state.script_editor_autocomplete_active {
                    self.state.deactivate_script_editor_autocomplete();
                } else if self.script_editor.mode() == AppMode::Edit {
                    let _ = self.script_editor.exit_edit_mode();
                } else {
                    self.exit_script_editor();
                    return Some(FocusIntent::Set(self.preview_focus_target()));
                }
                return None;
            }
            _ => return None,
        }

        if self.script_editor.text() != before {
            self.mark_script_changed();
        }
        self.sync_script_suggestions_after_change();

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

                if self.is_script_editor_focus(Some(focus))
                    && self.state.script_editor_autocomplete_active
                {
                    let _ = self.apply_script_suggestion();
                    return Ok(PageActionResult::none());
                }

                if self.is_script_preview_section_focus(Some(focus)) {
                    self.enter_script_editor();
                    return Ok(PageActionResult::focus(FocusIntent::Set(
                        self.script_editor_focus_target(),
                    )));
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
            .canvas_fields(AddLogicState::INPUT_FIELD_COUNT)
            .section(AddLogicSection::ScriptPreview as usize)
            .button(AddLogicButton::Save.index())
            .button(AddLogicButton::Cancel.index())
            .internal_canvas_field(SCRIPT_PREVIEW_FIELD_INDEX)
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_page() -> AddLogicPageState {
        let mut page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
        );
        page.state
            .set_table_columns("invoice", vec!["amount".to_string(), "tax".to_string()]);
        page.state
            .set_linked_table_names(vec!["department".to_string()]);
        page.enter_script_editor();
        page.enter_script_insert_mode();
        page
    }

    #[test]
    fn preview_focus_is_readonly_until_editor_is_entered() {
        let page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
        );

        assert_eq!(
            page.input_mode(Some(&page.preview_focus_target())),
            AppMode::ReadOnly
        );
    }

    #[test]
    fn focus_targets_keep_script_preview_as_pane_and_editor_internal() {
        let page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
        );

        assert_eq!(
            page.focus_targets(),
            vec![
                FocusTarget::CanvasField(0),
                FocusTarget::CanvasField(1),
                FocusTarget::CanvasField(2),
                FocusTarget::Section(AddLogicSection::ScriptPreview as usize),
                FocusTarget::Button(AddLogicButton::Save.index()),
                FocusTarget::Button(AddLogicButton::Cancel.index()),
                FocusTarget::InternalCanvasField(SCRIPT_PREVIEW_FIELD_INDEX),
            ]
        );
    }

    #[test]
    fn script_editor_enters_normal_mode_first_and_escape_returns_to_preview() {
        let mut page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
        );

        page.enter_script_editor();
        assert!(page.script_editor_fullscreen);
        assert_eq!(
            page.input_mode(Some(&page.script_editor_focus_target())),
            AppMode::ReadOnly
        );

        page.enter_script_insert_mode();
        assert_eq!(
            page.input_mode(Some(&page.script_editor_focus_target())),
            AppMode::Edit
        );

        assert_eq!(
            page.handle_script_key_event(AddLogicPageState::script_key_event(KeyCode::Esc)),
            None
        );
        assert_eq!(
            page.input_mode(Some(&page.script_editor_focus_target())),
            AppMode::ReadOnly
        );

        assert_eq!(
            page.handle_script_key_event(AddLogicPageState::script_key_event(KeyCode::Esc)),
            Some(FocusIntent::Set(page.preview_focus_target()))
        );
        assert!(!page.script_editor_fullscreen);
    }

    #[test]
    fn blank_script_does_not_offer_suggestions() {
        let mut page = make_page();

        page.refresh_script_editor_suggestions();

        assert!(!page.state.script_editor_autocomplete_active);
        assert!(page.state.script_editor_suggestions.is_empty());
    }

    #[test]
    fn at_symbol_triggers_reference_suggestions() {
        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);

        page.refresh_script_editor_suggestions();

        assert!(page.state.script_editor_autocomplete_active);
        assert!(page
            .state
            .script_editor_suggestions
            .iter()
            .any(|suggestion| suggestion.value_to_store == "@amount"));
        assert!(page
            .state
            .script_editor_suggestions
            .iter()
            .any(|suggestion| suggestion.value_to_store == "@department."));
    }

    #[test]
    fn table_prefix_suggests_linked_columns_and_suffixes() {
        let mut page = make_page();
        page.state
            .set_table_columns("department", vec!["bonus".to_string()]);
        let script = "@department.bo";
        page.script_editor.set_text(script);
        page.script_editor.set_cursor_position(
            script.chars().count(),
        );

        page.refresh_script_editor_suggestions();

        assert!(page
            .state
            .script_editor_suggestions
            .iter()
            .any(|suggestion| suggestion.value_to_store == "@department.bonus"));
        assert!(page
            .state
            .script_editor_suggestions
            .iter()
            .any(|suggestion| suggestion.value_to_store == "@department.bonus[0]"));
    }

    #[test]
    fn linked_table_template_places_cursor_after_dot() {
        let mut page = make_page();
        let template_index = page
            .build_root_reference_suggestions("@")
            .iter()
            .position(|suggestion| suggestion.value_to_store
                == "@department.")
            .expect("linked table template should exist");

        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);
        page.refresh_script_editor_suggestions();
        page.state.script_editor_selected_suggestion_index = Some(template_index);

        assert!(page.apply_script_suggestion());
        assert_eq!(page.script_editor.current_text(), "@department.");
        assert_eq!(
            page.script_editor.cursor_position(),
            "@department.".chars().count()
        );
    }

    #[test]
    fn select_accepts_script_suggestion_on_internal_editor_focus() {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let app_state = crate::state::app::state::AppState::new(
            login_tx,
            register_tx,
            save_table_tx,
            save_logic_tx,
            save_form_tx,
        )
        .expect("test app state should build");

        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);
        page.refresh_script_editor_suggestions();

        let result = page
            .handle_action(
                &app_state,
                &page.script_editor_focus_target(),
                &ResolvedAction::Keybind(KeybindAction::Navigation(
                    KeybindDefaults::Select,
                )),
            )
            .expect("select should succeed");

        assert!(result.focus_intent.is_none());
        assert_eq!(page.script_editor.current_text(), "@amount");
    }

    #[test]
    fn applying_script_suggestion_closes_dropdown_until_next_trigger() {
        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);
        page.refresh_script_editor_suggestions();

        assert!(page.state.script_editor_autocomplete_active);
        assert!(page.apply_script_suggestion());
        assert!(!page.state.script_editor_autocomplete_active);
        assert!(page.state.script_editor_suggestions.is_empty());
    }
}
