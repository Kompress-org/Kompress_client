use ratatui::widgets::TableState;
use tui_pages::canvas::{DataProvider, SuggestionItem, SuggestionTrigger};

const COLUMN_TYPES: &[&str] = &[
    "text",
    "boolean",
    "timestamptz",
    "money",
    "int",
    "bigint",
    "date",
    "decimal(10,2)",
];

const IMMUTABLE_VALUES: &[&str] = &["false", "true"];
const ROUNDING_VALUES: &[&str] = &["none", "half-up"];
const INDEXING_VALUES: &[&str] = &["no", "yes"];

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

/// Existing profile names matching `query`, shown as Profile-name suggestions.
///
/// Suggestions deliberately stay hidden until more than two characters have
/// been typed, so a blank or barely-started field is not noisy.
fn profile_name_suggestions(query: &str, available: &[String]) -> Vec<SuggestionItem> {
    if query.chars().count() <= 2 {
        return Vec::new();
    }
    let needle = query.to_lowercase();
    available
        .iter()
        .filter(|name| name.to_lowercase().starts_with(&needle))
        .map(|name| SuggestionItem {
            display_text: name.clone(),
            value_to_store: name.clone(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnDefinition {
    pub name: String,
    pub data_type: String,
    pub indexed: bool,
    pub money_mode: MoneyMode,
    /// Transient UI flag: column is marked with `[*]` for deletion.
    pub selected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyMode {
    Mutable,
    ImmutableExact,
    ImmutableRounded,
}

impl MoneyMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mutable => "mutable",
            Self::ImmutableExact => "immutable / exact",
            Self::ImmutableRounded => "immutable / half-up",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Mutable => Self::ImmutableExact,
            Self::ImmutableExact => Self::ImmutableRounded,
            Self::ImmutableRounded => Self::Mutable,
        }
    }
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
    pub base_currency: String,
    pub column_name_input: String,
    pub column_type_input: String,
    pub column_indexing_input: String,
    pub column_immutable_input: String,
    pub column_rounding_input: String,
    pub columns: Vec<ColumnDefinition>,
    pub links: Vec<LinkDefinition>,
    pub step: AddTableStep,
    pub relations_loaded_for_profile: Option<String>,
    pub focused_column_index: Option<usize>,
    pub column_table_state: TableState,
    pub link_table_state: TableState,
    pub has_unsaved_changes: bool,
    /// Existing profile names, used to power Profile-name suggestions.
    pub available_profiles: Vec<String>,
    /// Whether `available_profiles` has been loaded from the server yet.
    pub profiles_loaded: bool,
    /// Table names already defined in the target profile — a new table may
    /// not reuse one of these names.
    pub existing_profile_tables: Vec<String>,
}

impl Default for AddTableState {
    fn default() -> Self {
        Self {
            profile_name: "default".to_string(),
            profile_name_input: String::new(),
            creating_new_profile: false,
            table_name: String::new(),
            base_currency: "EUR".to_string(),
            column_name_input: String::new(),
            column_type_input: String::new(),
            column_indexing_input: "no".to_string(),
            column_immutable_input: "false".to_string(),
            column_rounding_input: "none".to_string(),
            columns: Vec::new(),
            links: Vec::new(),
            step: AddTableStep::Columns,
            relations_loaded_for_profile: None,
            focused_column_index: None,
            column_table_state: TableState::default(),
            link_table_state: TableState::default(),
            has_unsaved_changes: false,
            available_profiles: Vec::new(),
            profiles_loaded: false,
            existing_profile_tables: Vec::new(),
        }
    }
}

impl AddTableState {
    const TABLE_NAME_FIELD_INDEX: usize = 0;
    const BASE_CURRENCY_FIELD_INDEX: usize = 1;
    const COLUMN_NAME_FIELD_INDEX: usize = 2;
    const COLUMN_TYPE_FIELD_INDEX: usize = 3;
    const COLUMN_INDEXING_FIELD_INDEX: usize = 4;
    const COLUMN_IMMUTABLE_FIELD_INDEX: usize = 5;
    const COLUMN_ROUNDING_FIELD_INDEX: usize = 6;

    pub fn input_field_count(&self) -> usize {
        let base_count = if self.creating_new_profile { 6 } else { 5 };
        if self.is_money_column_input() {
            base_count + 1 + usize::from(self.is_immutable_column_input())
        } else {
            base_count
        }
    }

    fn is_money_column_input(&self) -> bool {
        self.column_type_input.trim().eq_ignore_ascii_case("money")
    }

    fn is_immutable_column_input(&self) -> bool {
        self.column_immutable_input
            .trim()
            .eq_ignore_ascii_case("true")
    }

    fn field_index(&self, index: usize) -> Option<usize> {
        if self.creating_new_profile {
            index.checked_sub(1)
        } else {
            Some(index)
        }
    }

    /// Whether the given canvas field is the editable Profile-name field.
    fn is_profile_name_field(&self, field_index: usize) -> bool {
        self.creating_new_profile && field_index == 0
    }

    pub fn add_column_from_inputs(&mut self) -> Option<String> {
        let column_name = self.column_name_input.trim().to_string();
        let column_type = self.column_type_input.trim().to_string();

        if column_name.is_empty() || column_type.is_empty() {
            return Some(crate::tr!("error-both-name-type-required"));
        }

        if self.columns.iter().any(|column| column.name == column_name) {
            return Some(crate::tr!("error-column-name-exists"));
        }

        self.columns.push(ColumnDefinition {
            name: column_name.clone(),
            data_type: column_type.clone(),
            indexed: self.column_indexing_input.trim().eq_ignore_ascii_case("yes"),
            money_mode: if column_type.eq_ignore_ascii_case("money")
                && self.column_immutable_input.trim().eq_ignore_ascii_case("true")
            {
                if self.column_rounding_input.trim().eq_ignore_ascii_case("half-up") {
                    MoneyMode::ImmutableRounded
                } else {
                    MoneyMode::ImmutableExact
                }
            } else {
                MoneyMode::Mutable
            },
            selected: false,
        });

        self.column_name_input.clear();
        self.column_type_input.clear();
        self.column_indexing_input = "no".to_string();
        self.column_immutable_input = "false".to_string();
        self.column_rounding_input = "none".to_string();
        self.has_unsaved_changes = true;

        Some(crate::tr!("status-column-added", "column" => column_name.clone()))
    }

    /// Toggles the `[*]` deletion mark on the column at `index`.
    pub fn toggle_column_selected(&mut self, index: usize) {
        if let Some(column) = self.columns.get_mut(index) {
            column.selected = !column.selected;
        }
    }

    /// Removes every column marked with `[*]`.
    ///
    /// Returns `Ok` with a summary message, or `Err` with a hint when no
    /// column is currently marked.
    pub fn delete_selected_columns(&mut self) -> Result<String, String> {
        let selected_count = self.columns.iter().filter(|column| column.selected).count();
        if selected_count == 0 {
            return Err(crate::tr!("error-no-columns-marked"));
        }

        self.columns.retain(|column| !column.selected);
        self.has_unsaved_changes = true;

        let next_selection = if self.columns.is_empty() {
            None
        } else {
            Some(
                self.focused_column_index
                    .unwrap_or(0)
                    .min(self.columns.len() - 1),
            )
        };
        self.column_table_state.select(next_selection);
        self.focused_column_index = next_selection;

        Ok(crate::tr!("status-columns-deleted", "count" => selected_count as i64))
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

    /// Profile name to validate and persist: the typed input while creating a
    /// new profile, otherwise the existing profile this table belongs to.
    ///
    /// `profile_name` itself is intentionally never overwritten while the page
    /// is open — it is the stable identity the buffer/router uses to keep this
    /// page alive instead of rebuilding it from scratch.
    pub fn effective_profile_name(&self) -> String {
        if self.creating_new_profile {
            self.profile_name_input.trim().to_string()
        } else {
            self.profile_name.clone()
        }
    }

    /// Whether the chosen table name collides with a table that already
    /// exists in the target profile. Always false for a brand-new profile,
    /// which has no tables yet.
    pub fn table_name_conflicts(&self) -> bool {
        !self.table_name.is_empty()
            && self
                .existing_profile_tables
                .iter()
                .any(|name| name == &self.table_name)
    }

    pub fn selected_index_names(&self) -> Vec<String> {
        self.columns
            .iter()
            .filter(|column| column.indexed)
            .map(|column| column.name.clone())
            .collect()
    }

    pub fn money_column_count(&self) -> usize {
        self.columns
            .iter()
            .filter(|column| column.data_type.eq_ignore_ascii_case("money"))
            .count()
    }

    pub fn money_column_mut(&mut self, money_index: usize) -> Option<&mut ColumnDefinition> {
        self.columns
            .iter_mut()
            .filter(|column| column.data_type.eq_ignore_ascii_case("money"))
            .nth(money_index)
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
            Some(Self::BASE_CURRENCY_FIELD_INDEX) => "Base currency",
            Some(Self::COLUMN_NAME_FIELD_INDEX) => "Column name",
            Some(Self::COLUMN_TYPE_FIELD_INDEX) => "Column type",
            Some(Self::COLUMN_INDEXING_FIELD_INDEX) => "Indexing",
            Some(Self::COLUMN_IMMUTABLE_FIELD_INDEX) => "Immutable",
            Some(Self::COLUMN_ROUNDING_FIELD_INDEX) => "Rounding",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        if self.creating_new_profile && index == 0 {
            return &self.profile_name_input;
        }

        match self.field_index(index) {
            Some(Self::TABLE_NAME_FIELD_INDEX) => &self.table_name,
            Some(Self::BASE_CURRENCY_FIELD_INDEX) => &self.base_currency,
            Some(Self::COLUMN_NAME_FIELD_INDEX) => &self.column_name_input,
            Some(Self::COLUMN_TYPE_FIELD_INDEX) => &self.column_type_input,
            Some(Self::COLUMN_INDEXING_FIELD_INDEX) => &self.column_indexing_input,
            Some(Self::COLUMN_IMMUTABLE_FIELD_INDEX) => &self.column_immutable_input,
            Some(Self::COLUMN_ROUNDING_FIELD_INDEX) => &self.column_rounding_input,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        if self.creating_new_profile && index == 0 {
            self.profile_name_input = value;
        } else {
            match self.field_index(index) {
                Some(Self::TABLE_NAME_FIELD_INDEX) => self.table_name = value,
                Some(Self::BASE_CURRENCY_FIELD_INDEX) => self.base_currency = value,
                Some(Self::COLUMN_NAME_FIELD_INDEX) => self.column_name_input = value,
                Some(Self::COLUMN_TYPE_FIELD_INDEX) => self.column_type_input = value,
                Some(Self::COLUMN_INDEXING_FIELD_INDEX) => self.column_indexing_input = value,
                Some(Self::COLUMN_IMMUTABLE_FIELD_INDEX) => self.column_immutable_input = value,
                Some(Self::COLUMN_ROUNDING_FIELD_INDEX) => self.column_rounding_input = value,
                _ => return,
            }
        }

        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        self.is_profile_name_field(field_index)
            || self.field_index(field_index) == Some(Self::COLUMN_TYPE_FIELD_INDEX)
            || self.field_index(field_index) == Some(Self::COLUMN_INDEXING_FIELD_INDEX)
            || self.field_index(field_index) == Some(Self::COLUMN_IMMUTABLE_FIELD_INDEX)
            || self.field_index(field_index) == Some(Self::COLUMN_ROUNDING_FIELD_INDEX)
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if self.is_profile_name_field(field_index)
            || self.field_index(field_index) == Some(Self::COLUMN_TYPE_FIELD_INDEX)
            || self.field_index(field_index) == Some(Self::COLUMN_INDEXING_FIELD_INDEX)
            || self.field_index(field_index) == Some(Self::COLUMN_IMMUTABLE_FIELD_INDEX)
            || self.field_index(field_index) == Some(Self::COLUMN_ROUNDING_FIELD_INDEX)
        {
            SuggestionTrigger::WhenFieldStarts
        } else {
            SuggestionTrigger::None
        }
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        if self.is_profile_name_field(field_index) {
            profile_name_suggestions(query, &self.available_profiles)
        } else if self.field_index(field_index) == Some(Self::COLUMN_TYPE_FIELD_INDEX) {
            column_type_suggestions_sync(query)
        } else if self.field_index(field_index) == Some(Self::COLUMN_INDEXING_FIELD_INDEX) {
            fixed_suggestions(query, INDEXING_VALUES)
        } else if self.field_index(field_index) == Some(Self::COLUMN_IMMUTABLE_FIELD_INDEX) {
            fixed_suggestions(query, IMMUTABLE_VALUES)
        } else if self.field_index(field_index) == Some(Self::COLUMN_ROUNDING_FIELD_INDEX) {
            fixed_suggestions(query, ROUNDING_VALUES)
        } else {
            Vec::new()
        }
    }
}

fn fixed_suggestions(query: &str, values: &[&str]) -> Vec<SuggestionItem> {
    let query = query.to_ascii_lowercase();
    values
        .iter()
        .filter(|value| query.is_empty() || value.starts_with(&query))
        .map(|value| SuggestionItem {
            display_text: (*value).to_string(),
            value_to_store: (*value).to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_suggestions_require_more_than_two_chars() {
        let profiles = vec!["billing".to_string(), "bookkeeping".to_string()];
        assert!(profile_name_suggestions("bi", &profiles).is_empty());

        let hits = profile_name_suggestions("bil", &profiles);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].value_to_store, "billing");
    }

    #[test]
    fn money_column_input_adds_immutable_and_rounding_fields() {
        let mut state = AddTableState::default();
        assert_eq!(state.field_count(), 5);
        assert_eq!(state.field_name(4), "Indexing");
        assert_eq!(state.field_value(4), "no");

        state.column_type_input = "money".to_string();

        assert_eq!(state.field_count(), 6);
        assert_eq!(state.field_name(5), "Immutable");
        assert_eq!(state.field_value(5), "false");

        state.column_immutable_input = "true".to_string();

        assert_eq!(state.field_count(), 7);
        assert_eq!(state.field_name(6), "Rounding");
        assert_eq!(state.field_value(6), "none");
    }

    #[test]
    fn money_inputs_set_new_column_behavior() {
        let mut state = AddTableState::default();
        state.column_name_input = "amount".to_string();
        state.column_type_input = "money".to_string();
        state.column_immutable_input = "true".to_string();
        state.column_rounding_input = "half-up".to_string();

        state.add_column_from_inputs();

        assert_eq!(state.columns[0].money_mode, MoneyMode::ImmutableRounded);
        assert_eq!(state.column_immutable_input, "false");
        assert_eq!(state.column_rounding_input, "none");
    }

    #[test]
    fn indexing_input_marks_new_column_as_indexed() {
        let mut state = AddTableState::default();
        state.column_name_input = "reference".to_string();
        state.column_type_input = "text".to_string();
        state.column_indexing_input = "yes".to_string();

        state.add_column_from_inputs();

        assert!(state.columns[0].indexed);
        assert_eq!(state.column_indexing_input, "no");
    }
}
