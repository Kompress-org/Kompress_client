use common::proto::kompress::table_validation::{
    FieldValidation, ValidationRuleDefinition, ValidationSetDefinition,
};
use std::collections::HashMap;
use tui_pages::canvas::{DataProvider, SuggestionItem, SuggestionTrigger};

// First element is the Fluent key for the display label; second is the stored
// value (a stable id, never translated).
const BOOLEAN_SUGGESTIONS: &[(&str, &str)] = &[("common-yes", "yes"), ("common-no", "no")];
const COUNT_MODE_SUGGESTIONS: &[(&str, &str)] = &[
    ("validation-suggest-characters", "chars"),
    ("validation-suggest-bytes", "bytes"),
    ("validation-suggest-display-width", "display_width"),
];
const MASK_STORAGE_SUGGESTIONS: &[(&str, &str)] = &[
    ("validation-suggest-mask-storage-raw", "raw"),
    ("validation-suggest-mask-storage-formatted", "formatted"),
];
const PRESET_SUGGESTIONS: &[(&str, &str)] = &[
    ("validation-suggest-custom", "custom"),
    ("validation-suggest-required-text", "required_text"),
    ("validation-suggest-exact-10", "exact_digits_10"),
    ("validation-suggest-phone", "phone_us"),
    ("validation-suggest-enum-list", "enum_list"),
];
const CHARACTER_RULE_SUGGESTIONS: &[(&str, &str)] = &[
    ("validation-suggest-none", "none"),
    ("validation-suggest-alphabetic", "alphabetic"),
    ("validation-suggest-numeric", "numeric"),
    ("validation-suggest-alphanumeric", "alphanumeric"),
    ("validation-suggest-exact-char", "exact"),
    ("validation-suggest-one-of", "one_of"),
    ("validation-suggest-regex", "regex"),
];
const RULE_SCOPE_SUGGESTIONS: &[(&str, &str)] = &[
    ("validation-suggest-all-chars", "all_chars"),
    ("validation-suggest-first-char", "first_char"),
    ("validation-suggest-custom-range", "custom_range"),
];
fn suggestions_from_pairs(query: &str, items: &[(&str, &str)]) -> Vec<SuggestionItem> {
    let query = query.trim().to_lowercase();
    items
        .iter()
        .filter_map(|(key, value)| {
            let display = crate::tr!(key);
            if query.is_empty()
                || display.to_lowercase().contains(&query)
                || value.to_lowercase().contains(&query)
            {
                Some(SuggestionItem::new(display, *value))
            } else {
                None
            }
        })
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
            Self::ValidationSet { name, .. } => {
                crate::tr!("validation-source-set", "name" => name.clone())
            }
            Self::GlobalRule { name, .. } => {
                crate::tr!("validation-source-rule", "name" => name.clone())
            }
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
    pub table_column_types: HashMap<String, common::field_type::FieldType>,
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
    pub mask_storage_input: String,
    pub external_validation_input: String,
    pub load_warning: Option<String>,
    pub has_unsaved_changes: bool,
}

impl AddValidationState {
    pub const INPUT_FIELD_COUNT: usize = 17;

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
    pub const MASK_STORAGE_INDEX: usize = 15;
    pub const EXTERNAL_VALIDATION_INDEX: usize = 16;

    pub fn new() -> Self {
        Self {
            profile_name: "default".to_string(),
            selected_table_id: None,
            selected_table_name: None,
            loaded_table_context_id: None,
            target_column: String::new(),
            table_columns: Vec::new(),
            table_column_types: HashMap::new(),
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
            mask_storage_input: "raw".to_string(),
            external_validation_input: "no".to_string(),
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
        self.mask_storage_input = "raw".to_string();
        self.external_validation_input = "no".to_string();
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
        // Locale is fixed at startup, so the localized labels are computed once
        // and stored for the program lifetime (the trait requires `&str`).
        static LABELS: std::sync::OnceLock<[String; 17]> = std::sync::OnceLock::new();
        let labels = LABELS.get_or_init(|| {
            [
                crate::tr!("field-preset"),
                crate::tr!("field-required"),
                crate::tr!("field-min-length"),
                crate::tr!("field-max-length"),
                crate::tr!("field-count-mode"),
                crate::tr!("field-character-rule"),
                crate::tr!("field-rule-scope"),
                crate::tr!("field-rule-start"),
                crate::tr!("field-rule-end"),
                crate::tr!("field-rule-value"),
                crate::tr!("field-allowed-values"),
                crate::tr!("field-allow-empty"),
                crate::tr!("field-case-insensitive"),
                crate::tr!("field-mask-pattern"),
                crate::tr!("field-mask-input-char"),
                crate::tr!("field-mask-storage"),
                crate::tr!("field-external-validation"),
            ]
        });
        match index {
            Self::PRESET_INDEX => labels[0].as_str(),
            Self::REQUIRED_INDEX => labels[1].as_str(),
            Self::MIN_LENGTH_INDEX => labels[2].as_str(),
            Self::MAX_LENGTH_INDEX => labels[3].as_str(),
            Self::COUNT_MODE_INDEX => labels[4].as_str(),
            Self::CHARACTER_RULE_INDEX => labels[5].as_str(),
            Self::RULE_SCOPE_INDEX => labels[6].as_str(),
            Self::RULE_START_INDEX => labels[7].as_str(),
            Self::RULE_END_INDEX => labels[8].as_str(),
            Self::RULE_VALUE_INDEX => labels[9].as_str(),
            Self::ALLOWED_VALUES_INDEX => labels[10].as_str(),
            Self::ALLOW_EMPTY_INDEX => labels[11].as_str(),
            Self::CASE_INSENSITIVE_INDEX => labels[12].as_str(),
            Self::MASK_PATTERN_INDEX => labels[13].as_str(),
            Self::MASK_INPUT_CHAR_INDEX => labels[14].as_str(),
            Self::MASK_STORAGE_INDEX => labels[15].as_str(),
            Self::EXTERNAL_VALIDATION_INDEX => labels[16].as_str(),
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
            Self::MASK_STORAGE_INDEX => &self.mask_storage_input,
            Self::EXTERNAL_VALIDATION_INDEX => &self.external_validation_input,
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
            Self::MASK_STORAGE_INDEX => self.mask_storage_input = value,
            Self::EXTERNAL_VALIDATION_INDEX => self.external_validation_input = value,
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
                | Self::MASK_STORAGE_INDEX
                | Self::EXTERNAL_VALIDATION_INDEX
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
            Self::MASK_STORAGE_INDEX => suggestions_from_pairs(query, MASK_STORAGE_SUGGESTIONS),
            Self::CHARACTER_RULE_INDEX => suggestions_from_pairs(query, CHARACTER_RULE_SUGGESTIONS),
            Self::RULE_SCOPE_INDEX => suggestions_from_pairs(query, RULE_SCOPE_SUGGESTIONS),
            _ => Vec::new(),
        }
    }

    fn accept_suggestion(
        &mut self,
        field_index: usize,
        _cursor_char: usize,
        suggestion: &SuggestionItem,
        _query: &tui_pages::canvas::SuggestionQuery,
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
