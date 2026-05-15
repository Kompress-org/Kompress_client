use canvas::{DataProvider, SuggestionItem, SuggestionTrigger};
use ratatui::widgets::TableState;
use serde::{Deserialize, Serialize};

const COLUMN_TYPES: &[&str] = &[
    "text",
    "string",
    "boolean",
    "timestamp",
    "timestamptz",
    "time",
    "money",
    "integer",
    "int",
    "biginteger",
    "bigint",
    "date",
    "decimal(10,2)",
];

fn column_type_suggestions_sync(query: &str) -> Vec<SuggestionItem> {
    let query = query.to_lowercase();
    COLUMN_TYPES
        .iter()
        .filter(|item| query.is_empty() || item.to_lowercase().starts_with(&query))
        .map(|item| SuggestionItem {
            display_text: (*item).to_string(),
            value_to_store: (*item).to_string(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnDefinition {
    pub name: String,
    pub data_type: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexDefinition {
    pub name: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDefinition {
    pub linked_table_name: String,
    pub is_required: bool,
    pub selected: bool,
}

#[derive(Debug, Clone)]
pub struct AddTableState {
    pub profile_name: String,
    pub profile_name_input: String,
    pub creating_new_profile: bool,
    pub table_name: String,
    pub table_name_input: String,
    pub column_name_input: String,
    pub column_type_input: String,
    pub columns: Vec<ColumnDefinition>,
    pub indexes: Vec<IndexDefinition>,
    pub links: Vec<LinkDefinition>,
    pub column_table_state: TableState,
    pub index_table_state: TableState,
    pub link_table_state: TableState,
    pub has_unsaved_changes: bool,
}

impl Default for AddTableState {
    fn default() -> Self {
        Self {
            profile_name: "default".to_string(),
            profile_name_input: String::new(),
            creating_new_profile: false,
            table_name: String::new(),
            table_name_input: String::new(),
            column_name_input: String::new(),
            column_type_input: String::new(),
            columns: Vec::new(),
            indexes: Vec::new(),
            links: Vec::new(),
            column_table_state: TableState::default(),
            index_table_state: TableState::default(),
            link_table_state: TableState::default(),
            has_unsaved_changes: false,
        }
    }
}

impl AddTableState {
    const TABLE_NAME_FIELD_INDEX: usize = 0;
    const COLUMN_NAME_FIELD_INDEX: usize = 1;
    const COLUMN_TYPE_FIELD_INDEX: usize = 2;

    pub fn input_field_count(&self) -> usize {
        if self.creating_new_profile {
            4
        } else {
            3
        }
    }

    fn field_index(&self, index: usize) -> Option<usize> {
        if self.creating_new_profile {
            index.checked_sub(1)
        } else {
            Some(index)
        }
    }

    pub fn add_column_from_inputs(&mut self) -> Option<String> {
        let table_name = self.table_name_input.trim().to_string();
        let column_name = self.column_name_input.trim().to_string();
        let column_type = self.column_type_input.trim().to_string();

        if !table_name.is_empty() && column_name.is_empty() && column_type.is_empty() {
            self.table_name = table_name;
            self.table_name_input.clear();
            self.has_unsaved_changes = true;
            return Some(format!("Table name set to '{}'.", self.table_name));
        }

        if column_name.is_empty() || column_type.is_empty() {
            return Some("Both column name and type are required".to_string());
        }

        if self.columns.iter().any(|column| column.name == column_name) {
            return Some("Column name already exists".to_string());
        }

        if !table_name.is_empty() {
            self.table_name = table_name;
            self.table_name_input.clear();
        }

        self.columns.push(ColumnDefinition {
            name: column_name.clone(),
            data_type: column_type.clone(),
            selected: false,
        });
        self.indexes.push(IndexDefinition {
            name: column_name.clone(),
            selected: false,
        });

        self.column_name_input.clear();
        self.column_type_input.clear();
        self.has_unsaved_changes = true;

        Some(format!("Column '{}' added successfully", column_name))
    }

    pub fn delete_selected_items(&mut self) -> Option<String> {
        let mut deleted_items = Vec::new();

        let selected_column_names: std::collections::HashSet<String> = self
            .columns
            .iter()
            .filter(|column| column.selected)
            .map(|column| column.name.clone())
            .collect();

        if !selected_column_names.is_empty() {
            self.columns.retain(|column| {
                if selected_column_names.contains(&column.name) {
                    deleted_items.push(format!("column '{}'", column.name));
                    false
                } else {
                    true
                }
            });
            self.indexes
                .retain(|index| !selected_column_names.contains(&index.name));
        }

        self.indexes.retain(|index| {
            if index.selected {
                deleted_items.push(format!("index '{}'", index.name));
                false
            } else {
                true
            }
        });

        self.links.retain(|link| {
            if link.selected {
                deleted_items.push(format!("link to '{}'", link.linked_table_name));
                false
            } else {
                true
            }
        });

        if deleted_items.is_empty() {
            return Some("No items selected for deletion".to_string());
        }

        self.has_unsaved_changes = true;
        self.column_table_state.select(None);
        self.index_table_state.select(None);
        self.link_table_state.select(None);

        Some(format!("Deleted: {}", deleted_items.join(", ")))
    }
}

impl DataProvider for AddTableState {
    fn field_count(&self) -> usize {
        self.input_field_count()
    }

    fn field_name(&self, index: usize) -> &str {
        if self.creating_new_profile && index == 0 {
            return "Profile name";
        }

        match self.field_index(index) {
            Some(Self::TABLE_NAME_FIELD_INDEX) => "Table name",
            Some(Self::COLUMN_NAME_FIELD_INDEX) => "Name",
            Some(Self::COLUMN_TYPE_FIELD_INDEX) => "Type",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        if self.creating_new_profile && index == 0 {
            return &self.profile_name_input;
        }

        match self.field_index(index) {
            Some(Self::TABLE_NAME_FIELD_INDEX) => &self.table_name_input,
            Some(Self::COLUMN_NAME_FIELD_INDEX) => &self.column_name_input,
            Some(Self::COLUMN_TYPE_FIELD_INDEX) => &self.column_type_input,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        if self.creating_new_profile && index == 0 {
            self.profile_name_input = value;
        } else {
            match self.field_index(index) {
                Some(Self::TABLE_NAME_FIELD_INDEX) => self.table_name_input = value,
                Some(Self::COLUMN_NAME_FIELD_INDEX) => self.column_name_input = value,
                Some(Self::COLUMN_TYPE_FIELD_INDEX) => self.column_type_input = value,
                _ => return,
            }
        }

        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        self.field_index(field_index) == Some(Self::COLUMN_TYPE_FIELD_INDEX)
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if self.field_index(field_index) == Some(Self::COLUMN_TYPE_FIELD_INDEX) {
            SuggestionTrigger::WhenFieldStarts
        } else {
            SuggestionTrigger::None
        }
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        if self.field_index(field_index) == Some(Self::COLUMN_TYPE_FIELD_INDEX) {
            column_type_suggestions_sync(query)
        } else {
            Vec::new()
        }
    }
}
