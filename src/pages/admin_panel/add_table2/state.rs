use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusQuery, FocusTarget, Focusable};
use crate::pages::admin_panel::add_table::state::AddTableState;
use crate::pages::admin_panel::add_table::suggestions::column_type_suggestions_sync;
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, FormEditor};
use crossterm::event::KeyCode;

define_buttons!(AddTable2Button {
    Canvas,
    AddColumn,
    Save,
    DeleteSelected,
    Cancel
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddTable2Section {
    Columns,
    Indexes,
    Links,
}

#[derive(Debug)]
pub struct AddTable2State {
    pub state: AddTableState,
    pub editor: FormEditor<AddTableState>,
}

impl Default for AddTable2State {
    fn default() -> Self {
        let state = AddTableState::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }
}

impl AddTable2State {
    pub fn new(profile_name: String) -> Self {
        let mut state = AddTableState::default();
        state.profile_name = profile_name;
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
        let in_type_field = self.editor.current_field() == 2;
        let in_edit_mode = self.editor.mode() == canvas::AppMode::Edit;

        if in_type_field && in_edit_mode {
            match key_event.code {
                KeyCode::Tab => {
                    if !self.editor.is_suggestions_active() {
                        if self.editor.trigger_suggestions().is_some() {
                            let items = column_type_suggestions_sync("");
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
                _ => {}
            }
        }

        self.editor.handle_key_event(key_event)
    }

    pub fn mode(&self) -> AppMode {
        self.editor.mode()
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
    }

    pub fn column_count(&self) -> usize {
        self.state.columns.len()
    }

    pub fn index_count(&self) -> usize {
        self.state.indexes.len()
    }

    pub fn link_count(&self) -> usize {
        self.state.links.len()
    }

    pub fn sync_from_focus_query(&mut self, focus_query: &FocusQuery) {
        self.state.column_table_state.select(None);
        self.state.index_table_state.select(None);
        self.state.link_table_state.select(None);

        match &focus_query.current {
            Some(FocusTarget::SectionItem { section: 0, item })
                if *item < self.state.columns.len() =>
            {
                self.state.column_table_state.select(Some(*item));
            }
            Some(FocusTarget::SectionItem { section: 1, item })
                if *item < self.state.indexes.len() =>
            {
                self.state.index_table_state.select(Some(*item));
            }
            Some(FocusTarget::SectionItem { section: 2, item })
                if *item < self.state.links.len() =>
            {
                self.state.link_table_state.select(Some(*item));
            }
            _ => {}
        }
    }

    fn add_column(&mut self) {
        self.sync_from_editor();
        self.state.add_column_from_inputs();
        self.sync_editor_from_state();
    }

    fn delete_selected(&mut self) {
        self.sync_from_editor();
        self.state.delete_selected_items();
        self.sync_editor_from_state();
    }

    fn toggle_section_item(&mut self, section: usize, item: usize) {
        self.sync_from_editor();

        match section {
            0 => {
                if let Some(column) = self.state.columns.get_mut(item) {
                    column.selected = !column.selected;
                    self.state.has_unsaved_changes = true;
                }
            }
            1 => {
                if let Some(index) = self.state.indexes.get_mut(item) {
                    index.selected = !index.selected;
                    self.state.has_unsaved_changes = true;
                }
            }
            2 => {
                if let Some(link) = self.state.links.get_mut(item) {
                    link.selected = !link.selected;
                    self.state.has_unsaved_changes = true;
                }
            }
            _ => {}
        }
        self.sync_editor_from_state();
    }

    fn try_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();

        if self.state.table_name.is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: "Cannot save: Table name is empty".to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.state.columns.is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: "Cannot save: No columns defined".to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveTable {
            draft: self.state.clone(),
        }))
    }
}

impl ActionHandler for AddTable2State {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.try_save().map(Into::into)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => Ok(PageActionResult::app(
                AppAction::Navigate(crate::buffer::AppView::Admin),
            )),
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select)) => {
                if self.editor.is_suggestions_active() {
                    let _ = self.editor.apply_suggestion();
                    return Ok(PageActionResult::none());
                }
                if let FocusTarget::Section(section) = focus {
                    let item_count = match section {
                        0 => self.column_count(),
                        1 => self.index_count(),
                        2 => self.link_count(),
                        _ => 0,
                    };
                    if item_count == 0 {
                        return Ok(PageActionResult::none());
                    }
                    return Ok(PageActionResult::focus(FocusIntent::EnterSection {
                        item_count,
                    }));
                }
                if let FocusTarget::SectionItem { section, item } = focus {
                    self.toggle_section_item(*section, *item);
                }
                Ok(PageActionResult::none())
            }
            ResolvedAction::Canvas(canvas::CanvasAction::SuggestionDown) => {
                if !self.editor.is_suggestions_active() {
                    if self.editor.trigger_suggestions().is_some() {
                        let items = column_type_suggestions_sync("");
                        self.editor.apply_suggestions(items);
                    }
                } else {
                    self.editor.suggestions_next();
                }
                Ok(PageActionResult::none())
            }
            ResolvedAction::Canvas(canvas::CanvasAction::SuggestionUp) => {
                if self.editor.is_suggestions_active() {
                    self.editor.suggestions_prev();
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddTable2Button::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            AddTable2Button::Save => self.try_save().map(Into::into),
            AddTable2Button::DeleteSelected => {
                self.delete_selected();
                Ok(PageActionResult::none())
            }
            AddTable2Button::Cancel => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Admin,
            ))),
            AddTable2Button::AddColumn => {
                self.add_column();
                Ok(PageActionResult::none())
            }
            AddTable2Button::Canvas => Ok(PageActionResult::none()),
        }
    }
}

impl Focusable for AddTable2State {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(AddTableState::INPUT_FIELD_COUNT)
            .button(AddTable2Button::AddColumn.index())
            .section(AddTable2Section::Columns as usize)
            .section(AddTable2Section::Indexes as usize)
            .section(AddTable2Section::Links as usize)
            .button(AddTable2Button::Save.index())
            .button(AddTable2Button::DeleteSelected.index())
            .button(AddTable2Button::Cancel.index())
            .build()
    }
}
