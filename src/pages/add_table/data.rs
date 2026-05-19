use canvas::{DataProvider, SuggestionItem, SuggestionTrigger};
use ratatui::widgets::TableState;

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
    pub indexed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMode {
    None,
    Optional,
    Required,
}

impl LinkMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Optional => "optional",
            Self::Required => "required",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::None => Self::Optional,
            Self::Optional => Self::Required,
            Self::Required => Self::None,
        }
    }

    pub fn is_active(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn is_required(self) -> bool {
        matches!(self, Self::Required)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddTableStep {
    Columns,
    Options,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDefinition {
    pub linked_table_name: String,
    pub mode: LinkMode,
}

#[derive(Debug, Clone)]
pub struct AddTableState {
    pub profile_name: String,
    pub profile_name_input: String,
    pub creating_new_profile: bool,
    pub table_name: String,
    pub column_name_input: String,
    pub column_type_input: String,
    pub columns: Vec<ColumnDefinition>,
    pub links: Vec<LinkDefinition>,
    pub step: AddTableStep,
    pub relations_loaded_for_profile: Option<String>,
    pub focused_column_index: Option<usize>,
    pub column_table_state: TableState,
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
            column_name_input: String::new(),
            column_type_input: String::new(),
            columns: Vec::new(),
            links: Vec::new(),
            step: AddTableStep::Columns,
            relations_loaded_for_profile: None,
            focused_column_index: None,
            column_table_state: TableState::default(),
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
        let column_name = self.column_name_input.trim().to_string();
        let column_type = self.column_type_input.trim().to_string();

        if column_name.is_empty() || column_type.is_empty() {
            return Some("Both column name and type are required".to_string());
        }

        if self.columns.iter().any(|column| column.name == column_name) {
            return Some("Column name already exists".to_string());
        }

        self.columns.push(ColumnDefinition {
            name: column_name.clone(),
            data_type: column_type.clone(),
            indexed: false,
        });

        self.column_name_input.clear();
        self.column_type_input.clear();
        self.has_unsaved_changes = true;

        Some(format!("Column '{}' added successfully", column_name))
    }

    pub fn delete_focused_column(&mut self) -> Option<String> {
        let Some(selected_index) = self.focused_column_index else {
            return Some("No column selected for deletion".to_string());
        };

        if selected_index >= self.columns.len() {
            self.column_table_state.select(None);
            return Some("No column selected for deletion".to_string());
        }

        let deleted_column = self.columns.remove(selected_index);

        self.has_unsaved_changes = true;
        let next_selection = if self.columns.is_empty() {
            None
        } else {
            Some(selected_index.min(self.columns.len() - 1))
        };
        self.column_table_state.select(next_selection);
        self.focused_column_index = next_selection;

        Some(format!("Deleted column '{}'", deleted_column.name))
    }

    pub fn set_available_relation_tables(&mut self, table_names: Vec<String>) {
        let previous_modes = self
            .links
            .iter()
            .map(|link| (link.linked_table_name.clone(), link.mode))
            .collect::<std::collections::HashMap<_, _>>();

        self.links = table_names
            .into_iter()
            .filter(|table_name| table_name != &self.table_name)
            .map(|linked_table_name| LinkDefinition {
                mode: previous_modes
                    .get(&linked_table_name)
                    .copied()
                    .unwrap_or(LinkMode::None),
                linked_table_name,
            })
            .collect();
    }

    pub fn selected_index_names(&self) -> Vec<String> {
        self.columns
            .iter()
            .filter(|column| column.indexed)
            .map(|column| column.name.clone())
            .collect()
    }

    pub fn preview_user_column_offset(&self) -> usize {
        2 + self
            .links
            .iter()
            .filter(|link| link.mode.is_active())
            .count()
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
            Some(Self::COLUMN_NAME_FIELD_INDEX) => "Column name",
            Some(Self::COLUMN_TYPE_FIELD_INDEX) => "Column type",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        if self.creating_new_profile && index == 0 {
            return &self.profile_name_input;
        }

        match self.field_index(index) {
            Some(Self::TABLE_NAME_FIELD_INDEX) => &self.table_name,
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
                Some(Self::TABLE_NAME_FIELD_INDEX) => self.table_name = value,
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
