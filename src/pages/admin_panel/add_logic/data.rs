use crate::config::binds::config::EditorKeybindingMode;
use canvas::{DataProvider, SuggestionItem};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptEditorSuggestion {
    pub display_text: String,
    pub value_to_store: String,
    pub cursor_offset: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct AddLogicState {
    pub profile_name: String,
    pub selected_table_id: Option<i64>,
    pub selected_table_name: Option<String>,
    pub logic_name_input: String,
    pub target_column_input: String,
    pub script_content: String,
    pub description_input: String,
    pub has_unsaved_changes: bool,
    pub editor_keybinding_mode: EditorKeybindingMode,
    pub table_columns_for_suggestions: Vec<String>,
    pub script_editor_autocomplete_active: bool,
    pub script_editor_suggestions: Vec<ScriptEditorSuggestion>,
    pub script_editor_selected_suggestion_index: Option<usize>,
    pub script_editor_replace_range: Option<(usize, usize)>,
    pub script_editor_filter_text: String,
    pub linked_table_names: Vec<String>,
    pub script_editor_awaiting_column_autocomplete: Option<String>,
    pub table_columns_by_table: HashMap<String, Vec<String>>,
}

impl AddLogicState {
    pub const INPUT_FIELD_COUNT: usize = 3;

    pub fn new() -> Self {
        Self {
            profile_name: "default".to_string(),
            selected_table_id: None,
            selected_table_name: None,
            logic_name_input: String::new(),
            target_column_input: String::new(),
            script_content: String::new(),
            description_input: String::new(),
            has_unsaved_changes: false,
            editor_keybinding_mode: EditorKeybindingMode::default(),
            table_columns_for_suggestions: Vec::new(),
            script_editor_autocomplete_active: false,
            script_editor_suggestions: Vec::new(),
            script_editor_selected_suggestion_index: None,
            script_editor_replace_range: None,
            script_editor_filter_text: String::new(),
            linked_table_names: Vec::new(),
            script_editor_awaiting_column_autocomplete: None,
            table_columns_by_table: HashMap::new(),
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

    pub fn set_table_columns(&mut self, table_name: &str, columns: Vec<String>) {
        if self.selected_table_name.as_deref() == Some(table_name) {
            self.table_columns_for_suggestions = columns.clone();
        }
        self.table_columns_by_table
            .insert(table_name.to_string(), columns);
    }

    pub fn columns_for_table(&self, table_name: &str) -> Option<&[String]> {
        self.table_columns_by_table
            .get(table_name)
            .map(|columns| columns.as_slice())
    }

    pub fn set_linked_table_names(&mut self, table_names: Vec<String>) {
        self.linked_table_names = table_names;
    }

    pub fn set_script_editor_suggestions(
        &mut self,
        suggestions: Vec<ScriptEditorSuggestion>,
        replace_range: Option<(usize, usize)>,
        filter_text: String,
    ) {
        self.script_editor_suggestions = suggestions;
        self.script_editor_selected_suggestion_index = if self.script_editor_suggestions.is_empty()
        {
            None
        } else {
            Some(0)
        };
        self.script_editor_autocomplete_active = !self.script_editor_suggestions.is_empty();
        self.script_editor_replace_range = replace_range;
        self.script_editor_filter_text = filter_text;
        self.script_editor_awaiting_column_autocomplete = None;
    }

    pub fn deactivate_script_editor_autocomplete(&mut self) {
        self.script_editor_autocomplete_active = false;
        self.script_editor_suggestions.clear();
        self.script_editor_selected_suggestion_index = None;
        self.script_editor_replace_range = None;
        self.script_editor_filter_text.clear();
    }
}

impl Default for AddLogicState {
    fn default() -> Self {
        Self::new()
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
