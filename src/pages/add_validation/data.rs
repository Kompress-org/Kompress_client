use canvas::{DataProvider, SuggestionItem, SuggestionTrigger};
use common::proto::komp_ac::table_validation::{
    FieldValidation, ValidationRuleDefinition, ValidationSetDefinition,
};

const BOOLEAN_SUGGESTIONS: &[(&str, &str)] = &[("Yes", "yes"), ("No", "no")];
const COUNT_MODE_SUGGESTIONS: &[(&str, &str)] = &[
    ("Characters", "chars"),
    ("Bytes", "bytes"),
    ("Display width", "display_width"),
];
const PRESET_SUGGESTIONS: &[(&str, &str)] = &[
    ("Custom", "custom"),
    ("Required text", "required_text"),
    ("Exact 10 digits", "exact_digits_10"),
    ("Phone number (10 digits)", "phone_us"),
    ("Allowed values list", "enum_list"),
];
const CHARACTER_RULE_SUGGESTIONS: &[(&str, &str)] = &[
    ("None", "none"),
    ("Alphabetic", "alphabetic"),
    ("Numeric", "numeric"),
    ("Alphanumeric", "alphanumeric"),
    ("Exact character", "exact"),
    ("One of characters", "one_of"),
    ("Regex", "regex"),
];
const RULE_SCOPE_SUGGESTIONS: &[(&str, &str)] = &[
    ("All characters", "all_chars"),
    ("First character", "first_char"),
    ("Custom range", "custom_range"),
];
const FORMATTER_TYPE_SUGGESTIONS: &[(&str, &str)] = &[
    ("None", ""),
    ("PSCFormatter", "PSCFormatter"),
    ("PhoneFormatter", "PhoneFormatter"),
    ("CreditCardFormatter", "CreditCardFormatter"),
    ("DateFormatter", "DateFormatter"),
];

fn suggestions_from_pairs(query: &str, items: &[(&str, &str)]) -> Vec<SuggestionItem> {
    let query = query.trim().to_lowercase();
    items
        .iter()
        .filter(|(display, value)| {
            query.is_empty()
                || display.to_lowercase().contains(&query)
                || value.to_lowercase().contains(&query)
        })
        .map(|(display, value)| SuggestionItem::new(*display, *value))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColumnValidationAssignmentSource {
    ValidationSet { name: String, index: usize },
    GlobalRule { name: String, index: usize },
}

impl ColumnValidationAssignmentSource {
    pub fn label(&self) -> String {
        match self {
            Self::ValidationSet { name, .. } => format!("SET {}", name),
            Self::GlobalRule { name, .. } => format!("RULE {}", name),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnValidationAssignment {
    pub column: String,
    pub pending_source: Option<ColumnValidationAssignmentSource>,
    pub dirty: bool,
}

#[derive(Clone, Debug)]
pub struct AddValidationState {
    pub profile_name: String,
    pub selected_table_id: Option<i64>,
    pub selected_table_name: Option<String>,
    pub loaded_table_context_id: Option<i64>,
    pub target_column: String,
    pub table_columns: Vec<String>,
    pub table_validations: Vec<FieldValidation>,
    pub pending_validation_removal: Option<String>,
    pub column_assignments: Vec<ColumnValidationAssignment>,
    pub validation_rules: Vec<ValidationRuleDefinition>,
    pub validation_sets: Vec<ValidationSetDefinition>,
    pub loaded_assignment_profile: Option<String>,
    pub selected_rule_index: Option<usize>,
    pub selected_set_index: Option<usize>,
    pub use_set_assignment: bool,
    pub preset_input: String,
    pub required_input: String,
    pub min_length_input: String,
    pub max_length_input: String,
    pub count_mode_input: String,
    pub character_rule_input: String,
    pub rule_scope_input: String,
    pub rule_start_input: String,
    pub rule_end_input: String,
    pub rule_value_input: String,
    pub allowed_values_input: String,
    pub allow_empty_input: String,
    pub case_insensitive_input: String,
    pub mask_pattern_input: String,
    pub mask_input_char_input: String,
    pub external_validation_input: String,
    pub formatter_type_input: String,
    pub formatter_options_input: String,
    pub load_warning: Option<String>,
    pub has_unsaved_changes: bool,
}

impl AddValidationState {
    pub const INPUT_FIELD_COUNT: usize = 18;

    pub const PRESET_INDEX: usize = 0;
    pub const REQUIRED_INDEX: usize = 1;
    pub const MIN_LENGTH_INDEX: usize = 2;
    pub const MAX_LENGTH_INDEX: usize = 3;
    pub const COUNT_MODE_INDEX: usize = 4;
    pub const CHARACTER_RULE_INDEX: usize = 5;
    pub const RULE_SCOPE_INDEX: usize = 6;
    pub const RULE_START_INDEX: usize = 7;
    pub const RULE_END_INDEX: usize = 8;
    pub const RULE_VALUE_INDEX: usize = 9;
    pub const ALLOWED_VALUES_INDEX: usize = 10;
    pub const ALLOW_EMPTY_INDEX: usize = 11;
    pub const CASE_INSENSITIVE_INDEX: usize = 12;
    pub const MASK_PATTERN_INDEX: usize = 13;
    pub const MASK_INPUT_CHAR_INDEX: usize = 14;
    pub const EXTERNAL_VALIDATION_INDEX: usize = 15;
    pub const FORMATTER_TYPE_INDEX: usize = 16;
    pub const FORMATTER_OPTIONS_INDEX: usize = 17;

    pub fn new() -> Self {
        Self {
            profile_name: "default".to_string(),
            selected_table_id: None,
            selected_table_name: None,
            loaded_table_context_id: None,
            target_column: String::new(),
            table_columns: Vec::new(),
            table_validations: Vec::new(),
            pending_validation_removal: None,
            column_assignments: Vec::new(),
            validation_rules: Vec::new(),
            validation_sets: Vec::new(),
            loaded_assignment_profile: None,
            selected_rule_index: None,
            selected_set_index: None,
            use_set_assignment: true,
            preset_input: "custom".to_string(),
            required_input: "no".to_string(),
            min_length_input: String::new(),
            max_length_input: String::new(),
            count_mode_input: "chars".to_string(),
            character_rule_input: "none".to_string(),
            rule_scope_input: "all_chars".to_string(),
            rule_start_input: String::new(),
            rule_end_input: String::new(),
            rule_value_input: String::new(),
            allowed_values_input: String::new(),
            allow_empty_input: "no".to_string(),
            case_insensitive_input: "no".to_string(),
            mask_pattern_input: String::new(),
            mask_input_char_input: "#".to_string(),
            external_validation_input: "no".to_string(),
            formatter_type_input: String::new(),
            formatter_options_input: String::new(),
            load_warning: None,
            has_unsaved_changes: false,
        }
    }

    pub fn needs_assignment_options_fetch(&self) -> bool {
        self.loaded_assignment_profile.as_deref() != Some(self.profile_name.as_str())
    }

    pub fn set_assignment_options(
        &mut self,
        rules: Vec<ValidationRuleDefinition>,
        sets: Vec<ValidationSetDefinition>,
    ) {
        self.validation_rules = rules;
        self.validation_sets = sets;
        self.loaded_assignment_profile = Some(self.profile_name.clone());
    }

    pub fn selected_rule(&self) -> Option<&ValidationRuleDefinition> {
        self.selected_rule_index
            .and_then(|index| self.validation_rules.get(index))
    }

    pub fn selected_set(&self) -> Option<&ValidationSetDefinition> {
        self.selected_set_index
            .and_then(|index| self.validation_sets.get(index))
    }

    pub fn reset_builder_fields(&mut self) {
        self.preset_input = "custom".to_string();
        self.required_input = "no".to_string();
        self.min_length_input.clear();
        self.max_length_input.clear();
        self.count_mode_input = "chars".to_string();
        self.character_rule_input = "none".to_string();
        self.rule_scope_input = "all_chars".to_string();
        self.rule_start_input.clear();
        self.rule_end_input.clear();
        self.rule_value_input.clear();
        self.allowed_values_input.clear();
        self.allow_empty_input = "no".to_string();
        self.case_insensitive_input = "no".to_string();
        self.mask_pattern_input.clear();
        self.mask_input_char_input = "#".to_string();
        self.external_validation_input = "no".to_string();
        self.formatter_type_input.clear();
        self.formatter_options_input.clear();
    }

    pub fn apply_preset_by_name(&mut self, preset: &str) {
        self.reset_builder_fields();
        self.preset_input = preset.to_string();

        match preset.trim().to_lowercase().as_str() {
            "required_text" => {
                self.required_input = "yes".to_string();
                self.min_length_input = "1".to_string();
            }
            "exact_digits_10" => {
                self.required_input = "yes".to_string();
                self.min_length_input = "10".to_string();
                self.max_length_input = "10".to_string();
                self.character_rule_input = "numeric".to_string();
            }
            "phone_us" => {
                self.required_input = "yes".to_string();
                self.min_length_input = "10".to_string();
                self.max_length_input = "10".to_string();
                self.character_rule_input = "numeric".to_string();
                self.mask_pattern_input = "(###) ###-####".to_string();
                self.mask_input_char_input = "#".to_string();
                self.formatter_type_input = "PhoneFormatter".to_string();
            }
            "enum_list" => {
                self.allowed_values_input = "value_a, value_b".to_string();
            }
            _ => {}
        }

        self.has_unsaved_changes = true;
    }
}

impl Default for AddValidationState {
    fn default() -> Self {
        Self::new()
    }
}

impl DataProvider for AddValidationState {
    fn field_count(&self) -> usize {
        Self::INPUT_FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            Self::PRESET_INDEX => "Preset",
            Self::REQUIRED_INDEX => "Required",
            Self::MIN_LENGTH_INDEX => "Min Length",
            Self::MAX_LENGTH_INDEX => "Max Length",
            Self::COUNT_MODE_INDEX => "Count Mode",
            Self::CHARACTER_RULE_INDEX => "Character Rule",
            Self::RULE_SCOPE_INDEX => "Rule Scope",
            Self::RULE_START_INDEX => "Rule Start",
            Self::RULE_END_INDEX => "Rule End",
            Self::RULE_VALUE_INDEX => "Rule Value",
            Self::ALLOWED_VALUES_INDEX => "Allowed Values",
            Self::ALLOW_EMPTY_INDEX => "Allow Empty",
            Self::CASE_INSENSITIVE_INDEX => "Case Insensitive",
            Self::MASK_PATTERN_INDEX => "Mask Pattern",
            Self::MASK_INPUT_CHAR_INDEX => "Mask Input Char",
            Self::EXTERNAL_VALIDATION_INDEX => "External Validation",
            Self::FORMATTER_TYPE_INDEX => "Formatter Type",
            Self::FORMATTER_OPTIONS_INDEX => "Formatter Options",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            Self::PRESET_INDEX => &self.preset_input,
            Self::REQUIRED_INDEX => &self.required_input,
            Self::MIN_LENGTH_INDEX => &self.min_length_input,
            Self::MAX_LENGTH_INDEX => &self.max_length_input,
            Self::COUNT_MODE_INDEX => &self.count_mode_input,
            Self::CHARACTER_RULE_INDEX => &self.character_rule_input,
            Self::RULE_SCOPE_INDEX => &self.rule_scope_input,
            Self::RULE_START_INDEX => &self.rule_start_input,
            Self::RULE_END_INDEX => &self.rule_end_input,
            Self::RULE_VALUE_INDEX => &self.rule_value_input,
            Self::ALLOWED_VALUES_INDEX => &self.allowed_values_input,
            Self::ALLOW_EMPTY_INDEX => &self.allow_empty_input,
            Self::CASE_INSENSITIVE_INDEX => &self.case_insensitive_input,
            Self::MASK_PATTERN_INDEX => &self.mask_pattern_input,
            Self::MASK_INPUT_CHAR_INDEX => &self.mask_input_char_input,
            Self::EXTERNAL_VALIDATION_INDEX => &self.external_validation_input,
            Self::FORMATTER_TYPE_INDEX => &self.formatter_type_input,
            Self::FORMATTER_OPTIONS_INDEX => &self.formatter_options_input,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            Self::PRESET_INDEX => self.preset_input = value,
            Self::REQUIRED_INDEX => self.required_input = value,
            Self::MIN_LENGTH_INDEX => self.min_length_input = value,
            Self::MAX_LENGTH_INDEX => self.max_length_input = value,
            Self::COUNT_MODE_INDEX => self.count_mode_input = value,
            Self::CHARACTER_RULE_INDEX => self.character_rule_input = value,
            Self::RULE_SCOPE_INDEX => self.rule_scope_input = value,
            Self::RULE_START_INDEX => self.rule_start_input = value,
            Self::RULE_END_INDEX => self.rule_end_input = value,
            Self::RULE_VALUE_INDEX => self.rule_value_input = value,
            Self::ALLOWED_VALUES_INDEX => self.allowed_values_input = value,
            Self::ALLOW_EMPTY_INDEX => self.allow_empty_input = value,
            Self::CASE_INSENSITIVE_INDEX => self.case_insensitive_input = value,
            Self::MASK_PATTERN_INDEX => self.mask_pattern_input = value,
            Self::MASK_INPUT_CHAR_INDEX => self.mask_input_char_input = value,
            Self::EXTERNAL_VALIDATION_INDEX => self.external_validation_input = value,
            Self::FORMATTER_TYPE_INDEX => self.formatter_type_input = value,
            Self::FORMATTER_OPTIONS_INDEX => self.formatter_options_input = value,
            _ => return,
        }

        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        matches!(
            field_index,
            Self::PRESET_INDEX
                | Self::REQUIRED_INDEX
                | Self::COUNT_MODE_INDEX
                | Self::CHARACTER_RULE_INDEX
                | Self::RULE_SCOPE_INDEX
                | Self::ALLOW_EMPTY_INDEX
                | Self::CASE_INSENSITIVE_INDEX
                | Self::EXTERNAL_VALIDATION_INDEX
                | Self::FORMATTER_TYPE_INDEX
        )
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if self.supports_suggestions(field_index) {
            SuggestionTrigger::WhenFieldStarts
        } else {
            SuggestionTrigger::None
        }
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        match field_index {
            Self::PRESET_INDEX => suggestions_from_pairs(query, PRESET_SUGGESTIONS),
            Self::REQUIRED_INDEX
            | Self::ALLOW_EMPTY_INDEX
            | Self::CASE_INSENSITIVE_INDEX
            | Self::EXTERNAL_VALIDATION_INDEX => suggestions_from_pairs(query, BOOLEAN_SUGGESTIONS),
            Self::COUNT_MODE_INDEX => suggestions_from_pairs(query, COUNT_MODE_SUGGESTIONS),
            Self::CHARACTER_RULE_INDEX => suggestions_from_pairs(query, CHARACTER_RULE_SUGGESTIONS),
            Self::RULE_SCOPE_INDEX => suggestions_from_pairs(query, RULE_SCOPE_SUGGESTIONS),
            Self::FORMATTER_TYPE_INDEX => suggestions_from_pairs(query, FORMATTER_TYPE_SUGGESTIONS),
            _ => Vec::new(),
        }
    }

    fn accept_suggestion(
        &mut self,
        field_index: usize,
        _cursor_char: usize,
        suggestion: &SuggestionItem,
        _query: &canvas::SuggestionQuery,
    ) -> usize {
        let value = suggestion.value_to_store.clone();
        self.set_field_value(field_index, value.clone());

        if field_index == Self::PRESET_INDEX {
            self.apply_preset_by_name(&value);
            return self.preset_input.chars().count();
        }

        value.chars().count()
    }
}
