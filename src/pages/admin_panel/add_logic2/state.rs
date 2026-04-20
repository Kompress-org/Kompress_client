use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::components::common::text_editor::TextEditor;
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusTarget, Focusable};
use crate::pages::admin_panel::add_logic::state::AddLogicState;
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, CanvasAction, FormEditor};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};

define_buttons!(AddLogic2Button { Save, Cancel });

const SCRIPT_PREVIEW_FIELD_INDEX: usize = AddLogicState::INPUT_FIELD_COUNT;

#[derive(Debug)]
pub struct AddLogic2State {
    pub state: AddLogicState,
    pub editor: FormEditor<AddLogicState>,
    pub script_editor_fullscreen: bool,
}

impl Default for AddLogic2State {
    fn default() -> Self {
        let state = AddLogicState::default();
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            script_editor_fullscreen: false,
        }
    }
}

impl AddLogic2State {
    pub fn new(profile_name: String, table_id: i64, table_name: String) -> Self {
        let mut state = AddLogicState::default();
        state.profile_name = profile_name;
        state.selected_table_id = Some(table_id);
        state.selected_table_name = Some(table_name);
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            script_editor_fullscreen: false,
        }
    }

    pub fn sync_from_editor(&mut self) {
        self.state = self.editor.data_provider().clone();
    }

    pub fn sync_editor_from_state(&mut self) {
        *self.editor.data_provider_mut() = self.state.clone();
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
        self.script_editor_fullscreen = true;
    }

    pub fn exit_script_editor(&mut self) {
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
                            let items = self.state.column_suggestions_sync(&query);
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
                    if self.editor.is_suggestions_active() {
                        if self.editor.trigger_suggestions().is_some() {
                            let query = self.editor.current_text();
                            let items = self.state.column_suggestions_sync(&query);
                            self.editor.apply_suggestions(items);
                        }
                    }
                    return outcome;
                }
                KeyCode::Backspace | KeyCode::Delete => {
                    let outcome = self.editor.handle_key_event(key_event);
                    if self.editor.is_suggestions_active() {
                        if self.editor.trigger_suggestions().is_some() {
                            let query = self.editor.current_text();
                            let items = self.state.column_suggestions_sync(&query);
                            self.editor.apply_suggestions(items);
                        }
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

        let changed = {
            let mut editor_borrow = self.state.script_content_editor.borrow_mut();
            TextEditor::handle_input(
                &mut editor_borrow,
                key_event,
                &self.state.editor_keybinding_mode,
                &mut self.state.vim_state,
            )
        };

        if changed {
            self.state.has_unsaved_changes = true;
        }

        true
    }

    pub fn handle_script_canvas_action(
        &mut self,
        action: &CanvasAction,
    ) -> Option<crate::focus_manager::FocusIntent> {
        use crate::focus_manager::FocusIntent;

        if !self.script_editor_fullscreen {
            return match action {
                CanvasAction::MoveUp
                | CanvasAction::PrevField
                | CanvasAction::MoveLeft => Some(FocusIntent::Prev),
                CanvasAction::MoveDown
                | CanvasAction::NextField
                | CanvasAction::MoveRight => Some(FocusIntent::Next),
                _ => None,
            };
        }

        if let Some(key_event) = Self::canvas_action_to_key_event(action) {
            self.handle_script_key_event(key_event);
        }

        None
    }

    fn canvas_action_to_key_event(action: &CanvasAction) -> Option<KeyEvent> {
        let code = match action {
            CanvasAction::InsertChar(c) => KeyCode::Char(*c),
            CanvasAction::DeleteBackward => KeyCode::Backspace,
            CanvasAction::DeleteForward => KeyCode::Delete,
            CanvasAction::MoveLeft => KeyCode::Left,
            CanvasAction::MoveRight => KeyCode::Right,
            CanvasAction::MoveUp => KeyCode::Up,
            CanvasAction::MoveDown => KeyCode::Down,
            CanvasAction::MoveLineStart => KeyCode::Home,
            CanvasAction::MoveLineEnd => KeyCode::End,
            CanvasAction::OpenLineBelow => KeyCode::Char('o'),
            CanvasAction::OpenLineAbove => KeyCode::Char('O'),
            CanvasAction::NextField => KeyCode::Tab,
            CanvasAction::PrevField => KeyCode::BackTab,
            CanvasAction::ExitEditMode | CanvasAction::ExitSuggestions => KeyCode::Esc,
            CanvasAction::SelectSuggestion => KeyCode::Enter,
            _ => return None,
        };

        Some(KeyEvent {
            code,
            modifiers: if matches!(action, CanvasAction::OpenLineAbove) {
                KeyModifiers::SHIFT
            } else {
                KeyModifiers::empty()
            },
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        })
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

        let script_content = {
            let editor = self.state.script_content_editor.borrow();
            editor.lines().join("\n")
        };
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

impl ActionHandler for AddLogic2State {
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
                Ok(PageActionResult::app(AppAction::Navigate(
                    crate::buffer::AppView::Admin,
                )))
            }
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
                        let items = self.state.column_suggestions_sync(&query);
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
        let Some(button) = AddLogic2Button::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            AddLogic2Button::Save => self.validate_for_save().map(Into::into),
            AddLogic2Button::Cancel => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Admin,
            ))),
        }
    }
}

impl Focusable for AddLogic2State {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(AddLogicState::INPUT_FIELD_COUNT + 1)
            .button(AddLogic2Button::Save.index())
            .button(AddLogic2Button::Cancel.index())
            .build()
    }
}
