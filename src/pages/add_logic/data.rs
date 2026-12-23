use common::blueprint::ScriptEnforcement;
use crate::config::binds::config::EditorKeybindingMode;
use std::collections::HashMap;
use tui_pages::canvas::{
    DataProvider, SuggestionItem, SuggestionQuery, SuggestionTrigger, TextAreaDataProvider,
    TextAreaProvider,
};

#[derive(Clone, Debug)]
pub struct AddLogicState {
    pub profile_name: String,
    pub selected_table_id: Option<i64>,
    pub selected_table_name: Option<String>,
    pub target_column: String,
    pub logic_name_input: String,
    pub script_content: String,
    pub adding_formula: bool,
    pub enforcement: ScriptEnforcement,
    pub description_input: String,
    pub display_equation_input: String,
    pub has_unsaved_changes: bool,
    pub editor_keybinding_mode: EditorKeybindingMode,
    pub linked_table_names: Vec<String>,
    pub available_table_names: Vec<String>,
    pub table_relationships: HashMap<String, Vec<String>>,
    pub table_columns_by_table: HashMap<String, Vec<String>>,
    pub table_column_types_by_table: HashMap<String, HashMap<String, common::field_type::FieldType>>,
}

#[derive(Debug)]
pub struct AddLogicScriptProvider {
    text: TextAreaProvider,
    references: kompress_app::logic::ReferenceContext,
}

impl AddLogicState {
    pub const INPUT_FIELD_COUNT: usize = 3;

    pub fn new() -> Self {
        Self {
            profile_name: "default".to_string(),
            selected_table_id: None,
            selected_table_name: None,
            target_column: String::new(),
            logic_name_input: String::new(),
            script_content: String::new(),
            adding_formula: false,
            enforcement: ScriptEnforcement::Strict,
            description_input: String::new(),
            display_equation_input: String::new(),
            has_unsaved_changes: false,
            editor_keybinding_mode: EditorKeybindingMode::default(),
            linked_table_names: Vec::new(),
            available_table_names: Vec::new(),
            table_relationships: HashMap::new(),
            table_columns_by_table: HashMap::new(),
            table_column_types_by_table: HashMap::new(),
        }
    }

    pub fn set_table_columns(&mut self, table_name: &str, columns: Vec<String>) {
        self.table_columns_by_table
            .insert(table_name.to_string(), columns);
    }

    pub fn set_table_columns_with_types(
        &mut self,
        table_name: &str,
        columns: Vec<(String, common::field_type::FieldType)>,
    ) {
        let mut column_names = Vec::with_capacity(columns.len());
        let mut column_types = HashMap::with_capacity(columns.len());

        for (name, data_type) in columns {
            column_types.insert(name.clone(), data_type);
            column_names.push(name);
        }

        self.table_columns_by_table
            .insert(table_name.to_string(), column_names);
        self.table_column_types_by_table
            .insert(table_name.to_string(), column_types);
    }

    pub fn column_type_for(
        &self,
        table_name: &str,
        column_name: &str,
    ) -> Option<&common::field_type::FieldType> {
        self.table_column_types_by_table
            .get(table_name)
            .and_then(|columns| columns.get(column_name))
    }

    pub fn set_linked_table_names(&mut self, table_names: Vec<String>) {
        self.linked_table_names = table_names;
    }

    pub fn set_available_table_names(&mut self, table_names: Vec<String>) {
        self.available_table_names = table_names;
    }

    pub fn set_table_relationships(&mut self, relationships: HashMap<String, Vec<String>>) {
        self.table_relationships = relationships;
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
        // Locale is fixed at startup, so the localized labels are computed once
        // and stored for the program lifetime (the trait requires `&str`).
        static LABELS: std::sync::OnceLock<[String; 3]> = std::sync::OnceLock::new();
        let labels = LABELS.get_or_init(|| {
            [
                crate::tr!("field-logic-name"),
                crate::tr!("field-description"),
                crate::tr!("field-display-equation"),
            ]
        });
        labels.get(index).map(String::as_str).unwrap_or("")
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.logic_name_input,
            1 => &self.description_input,
            2 => &self.display_equation_input,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.logic_name_input = value,
            1 => self.description_input = value,
            2 => self.display_equation_input = value,
            _ => return,
        }

        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        let _ = field_index;
        false
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        let _ = field_index;
        SuggestionTrigger::None
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        let _ = (field_index, query);
        Vec::new()
    }
}

impl AddLogicScriptProvider {
    pub fn from_text<S: Into<String>>(text: S) -> Self {
        Self {
            text: TextAreaProvider::from_text(text),
            references: Default::default(),
        }
    }

    pub fn sync_context(
        &mut self,
        current_table_name: Option<String>,
        linked_table_names: Vec<String>,
        available_table_names: Vec<String>,
        table_relationships: HashMap<String, Vec<String>>,
        table_columns_by_table: HashMap<String, Vec<String>>,
        table_column_types_by_table: HashMap<String, HashMap<String, common::field_type::FieldType>>,
    ) {
        self.references.current_table_name = current_table_name;
        self.references.linked_table_names = linked_table_names;
        self.references.available_table_names = available_table_names;
        self.references.table_relationships = table_relationships;
        self.references.table_columns_by_table = table_columns_by_table;
        self.references.table_column_types_by_table = table_column_types_by_table;
    }

    pub fn awaiting_column_autocomplete(&self) -> Option<String> {
        self.references.awaiting_column_autocomplete()
    }

    pub fn clear_awaiting_column_autocomplete(&self) {
        self.references.clear_awaiting_column_autocomplete();
    }

    fn char_to_byte_idx(text: &str, char_idx: usize) -> usize {
        text.char_indices()
            .nth(char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or(text.len())
    }
}

impl DataProvider for AddLogicScriptProvider {
    fn field_count(&self) -> usize {
        self.text.field_count()
    }

    fn field_name(&self, index: usize) -> &str {
        self.text.field_name(index)
    }

    fn field_value(&self, index: usize) -> &str {
        self.text.field_value(index)
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        self.text.set_field_value(index, value);
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        true
    }

    fn suggestion_trigger(&self, _field_index: usize) -> SuggestionTrigger {
        SuggestionTrigger::WhenFieldStarts
    }

    fn suggestion_query(&self, field_index: usize, cursor_char: usize) -> Option<SuggestionQuery> {
        let query = self
            .references
            .suggestion_query(self.field_value(field_index), cursor_char)?;
        Some(SuggestionQuery::with_replace_range(
            query.query,
            query.replace_range?,
        ))
    }

    fn fetch_suggestions_sync(&self, _field_index: usize, query: &str) -> Vec<SuggestionItem> {
        let suggestions = self.references.suggestions(query);
        suggestions
            .into_iter()
            .map(|item| SuggestionItem::new(item.display_text, item.value_to_store))
            .collect()
    }

    fn accept_suggestion(
        &mut self,
        field_index: usize,
        _cursor_char: usize,
        suggestion: &SuggestionItem,
        query: &SuggestionQuery,
    ) -> usize {
        let line = self.field_value(field_index).to_string();

        let Some((replace_start, replace_end)) = query.replace_range else {
            let value = suggestion.value_to_store.clone();
            let cursor = value.chars().count();
            self.set_field_value(field_index, value);
            return cursor;
        };

        let start_byte = Self::char_to_byte_idx(&line, replace_start);
        let end_byte = Self::char_to_byte_idx(&line, replace_end);

        let mut updated_line = String::new();
        updated_line.push_str(&line[..start_byte]);
        updated_line.push_str(&suggestion.value_to_store);
        updated_line.push_str(&line[end_byte..]);
        self.set_field_value(field_index, updated_line);

        replace_start + suggestion.value_to_store.chars().count()
    }
}

impl TextAreaDataProvider for AddLogicScriptProvider {
    fn from_text(text: String) -> Self
    where
        Self: Sized,
    {
        AddLogicScriptProvider::from_text(text)
    }

    fn to_text(&self) -> String {
        self.text.to_text()
    }

    fn set_text(&mut self, text: String) {
        self.text.set_text(text);
    }

    fn line_count(&self) -> usize {
        self.text.line_count()
    }

    fn split_line_at(&mut self, line_idx: usize, at_char: usize) -> usize {
        self.text.split_line_at(line_idx, at_char)
    }

    fn join_with_next(&mut self, line_idx: usize) -> Option<usize> {
        self.text.join_with_next(line_idx)
    }

    fn join_with_prev(&mut self, line_idx: usize) -> Option<(usize, usize)> {
        self.text.join_with_prev(line_idx)
    }

    fn insert_blank_line_after(&mut self, line_idx: usize) -> usize {
        self.text.insert_blank_line_after(line_idx)
    }

    fn insert_blank_line_before(&mut self, line_idx: usize) -> usize {
        self.text.insert_blank_line_before(line_idx)
    }
}
