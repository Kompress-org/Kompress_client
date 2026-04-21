use crate::components::common::text_editor::{TextEditor, VimState};
use crate::config::binds::config::{EditorConfig, EditorKeybindingMode};
use canvas::{DataProvider, SuggestionItem};
use std::cell::RefCell;
use std::rc::Rc;
use tui_textarea::TextArea;

#[derive(Clone, Debug)]
pub struct AddLogicState {
    pub profile_name: String,
    pub selected_table_id: Option<i64>,
    pub selected_table_name: Option<String>,
    pub logic_name_input: String,
    pub target_column_input: String,
    pub script_content_editor: Rc<RefCell<TextArea<'static>>>,
    pub description_input: String,
    pub has_unsaved_changes: bool,
    pub editor_keybinding_mode: EditorKeybindingMode,
    pub vim_state: VimState,
    pub table_columns_for_suggestions: Vec<String>,
    pub script_editor_autocomplete_active: bool,
    pub script_editor_suggestions: Vec<String>,
    pub script_editor_selected_suggestion_index: Option<usize>,
    pub script_editor_trigger_position: Option<(usize, usize)>,
    pub all_table_names: Vec<String>,
    pub script_editor_filter_text: String,
    pub same_profile_table_names: Vec<String>,
    pub script_editor_awaiting_column_autocomplete: Option<String>,
}

impl AddLogicState {
    pub const INPUT_FIELD_COUNT: usize = 3;

    pub fn new(editor_config: &EditorConfig) -> Self {
        Self {
            profile_name: "default".to_string(),
            selected_table_id: None,
            selected_table_name: None,
            logic_name_input: String::new(),
            target_column_input: String::new(),
            script_content_editor: Rc::new(RefCell::new(TextEditor::new_textarea(editor_config))),
            description_input: String::new(),
            has_unsaved_changes: false,
            editor_keybinding_mode: editor_config.keybinding_mode.clone(),
            vim_state: VimState::default(),
            table_columns_for_suggestions: Vec::new(),
            script_editor_autocomplete_active: false,
            script_editor_suggestions: Vec::new(),
            script_editor_selected_suggestion_index: None,
            script_editor_trigger_position: None,
            all_table_names: Vec::new(),
            script_editor_filter_text: String::new(),
            same_profile_table_names: Vec::new(),
            script_editor_awaiting_column_autocomplete: None,
        }
    }

    pub fn column_suggestions_sync(&self, query: &str) -> Vec<SuggestionItem> {
        let query = query.to_lowercase();
        self.table_columns_for_suggestions
            .iter()
            .filter(|column| query.is_empty() || column.to_lowercase().contains(&query))
            .map(|column| SuggestionItem {
                display_text: column.clone(),
                value_to_store: column.clone(),
            })
            .collect()
    }

    pub fn set_table_columns(&mut self, columns: Vec<String>) {
        self.table_columns_for_suggestions = columns;
    }

    pub fn set_all_table_names(&mut self, table_names: Vec<String>) {
        self.all_table_names = table_names;
    }

    pub fn set_same_profile_table_names(&mut self, table_names: Vec<String>) {
        self.same_profile_table_names = table_names;
    }

    pub fn set_columns_for_table_autocomplete(&mut self, columns: Vec<String>) {
        self.script_editor_suggestions = columns;
        self.script_editor_selected_suggestion_index = if self.script_editor_suggestions.is_empty()
        {
            None
        } else {
            Some(0)
        };
        self.script_editor_autocomplete_active = !self.script_editor_suggestions.is_empty();
        self.script_editor_awaiting_column_autocomplete = None;
    }

    pub fn deactivate_script_editor_autocomplete(&mut self) {
        self.script_editor_autocomplete_active = false;
        self.script_editor_suggestions.clear();
        self.script_editor_selected_suggestion_index = None;
        self.script_editor_trigger_position = None;
        self.script_editor_filter_text.clear();
    }
}

impl Default for AddLogicState {
    fn default() -> Self {
        Self::new(&EditorConfig::default())
    }
}

impl DataProvider for AddLogicState {
    fn field_count(&self) -> usize {
        Self::INPUT_FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            0 => "Logic Name",
            1 => "Target Column",
            2 => "Description",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.logic_name_input,
            1 => &self.target_column_input,
            2 => &self.description_input,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.logic_name_input = value,
            1 => self.target_column_input = value,
            2 => self.description_input = value,
            _ => return,
        }

        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        field_index == 1
    }
}
