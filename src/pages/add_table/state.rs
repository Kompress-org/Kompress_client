use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusQuery, FocusTarget, Focusable};
use crate::pages::add_table::data::AddTableState;
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, FormEditor};

define_buttons!(AddTableButton {
    Canvas,
    AddColumn,
    Save,
    DeleteSelected,
    Cancel
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddTableSection {
    Columns,
    Indexes,
    Links,
}

#[derive(Debug)]
pub struct AddTablePageState {
    pub state: AddTableState,
    pub editor: FormEditor<AddTableState>,
}

impl Default for AddTablePageState {
    fn default() -> Self {
        let state = AddTableState::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }
}

impl AddTablePageState {
    pub fn new(profile_name: String) -> Self {
        let creating_new_profile = profile_name.is_empty();
        let state = AddTableState {
            profile_name,
            creating_new_profile,
            ..AddTableState::default()
        };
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

        if self.state.creating_new_profile {
            let profile_name = self.state.profile_name_input.trim().to_string();
            if profile_name.is_empty() {
                return Ok(Some(AppAction::ShowDialog {
                    title: "Save Error".to_string(),
                    message: "Cannot save: Profile name is empty".to_string(),
                    buttons: vec!["OK".to_string()],
                    purpose: DialogPurpose::LoginFailed,
                }));
            }
            self.state.profile_name = profile_name;
            self.sync_editor_from_state();
        }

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

impl ActionHandler for AddTablePageState {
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
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(PageActionResult::app(AppAction::CloseCurrentBuffer))
            }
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
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddTableButton::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            AddTableButton::Save => self.try_save().map(Into::into),
            AddTableButton::DeleteSelected => {
                self.delete_selected();
                Ok(PageActionResult::none())
            }
            AddTableButton::Cancel => Ok(PageActionResult::app(AppAction::CloseCurrentBuffer)),
            AddTableButton::AddColumn => {
                self.add_column();
                Ok(PageActionResult::none())
            }
            AddTableButton::Canvas => Ok(PageActionResult::none()),
        }
    }
}

impl Focusable for AddTablePageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(self.state.input_field_count())
            .button(AddTableButton::AddColumn.index())
            .section(AddTableSection::Columns as usize)
            .section(AddTableSection::Indexes as usize)
            .section(AddTableSection::Links as usize)
            .button(AddTableButton::Save.index())
            .button(AddTableButton::DeleteSelected.index())
            .button(AddTableButton::Cancel.index())
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::executor::action::AppAction;
    use canvas::DataProvider;

    #[test]
    fn new_without_profile_requests_new_profile_name() {
        let page = AddTablePageState::new(String::new());

        assert!(page.state.creating_new_profile);
        assert_eq!(page.state.input_field_count(), 4);
        assert_eq!(page.state.field_name(0), "Profile name");
        assert_eq!(page.state.field_name(1), "Table name");
        assert!(!page.state.supports_suggestions(0));
        assert!(page.state.supports_suggestions(3));
    }

    #[test]
    fn save_requires_profile_name_when_creating_new_profile() {
        let mut page = AddTablePageState::new(String::new());
        page.state.table_name = "invoice".to_string();
        page.state.columns.push(crate::pages::add_table::data::ColumnDefinition {
            name: "total".to_string(),
            data_type: "integer".to_string(),
            selected: false,
        });
        page.sync_editor_from_state();

        let result = page.try_save().unwrap();

        match result {
            Some(AppAction::ShowDialog { title, message, .. }) => {
                assert_eq!(title, "Save Error");
                assert_eq!(message, "Cannot save: Profile name is empty");
            }
            other => panic!("expected profile-name save error, got {:?}", other),
        }
    }

    #[test]
    fn save_uses_entered_profile_name_when_creating_new_profile() {
        let mut page = AddTablePageState::new(String::new());
        page.state.profile_name_input = "billing".to_string();
        page.state.table_name = "invoice".to_string();
        page.state.columns.push(crate::pages::add_table::data::ColumnDefinition {
            name: "total".to_string(),
            data_type: "integer".to_string(),
            selected: false,
        });
        page.sync_editor_from_state();

        let result = page.try_save().unwrap();

        match result {
            Some(AppAction::TriggerSaveTable { draft }) => {
                assert!(draft.creating_new_profile);
                assert_eq!(draft.profile_name, "billing");
            }
            other => panic!("expected save-table action, got {:?}", other),
        }
    }
}
