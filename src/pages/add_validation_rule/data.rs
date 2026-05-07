use crate::pages::add_validation::data::AddValidationState;
use canvas::{DataProvider, SuggestionItem, SuggestionQuery, SuggestionTrigger};

#[derive(Clone, Debug)]
pub struct AddValidationRuleState {
    pub profile_name: String,
    pub set_local: bool,
    pub rule_name_input: String,
    pub description_input: String,
    pub validation: AddValidationState,
    pub has_unsaved_changes: bool,
}

impl AddValidationRuleState {
    pub const RULE_FIELD_COUNT: usize = 2;
    pub const INPUT_FIELD_COUNT: usize =
        Self::RULE_FIELD_COUNT + AddValidationState::INPUT_FIELD_COUNT;

    pub const RULE_NAME_INDEX: usize = 0;
    pub const DESCRIPTION_INDEX: usize = 1;

    pub fn new(profile_name: String, set_local: bool) -> Self {
        let mut validation = AddValidationState::default();
        validation.target_column.clear();

        Self {
            profile_name,
            set_local,
            rule_name_input: String::new(),
            description_input: String::new(),
            validation,
            has_unsaved_changes: false,
        }
    }

    fn validation_field_index(index: usize) -> Option<usize> {
        index.checked_sub(Self::RULE_FIELD_COUNT)
            .filter(|index| *index < AddValidationState::INPUT_FIELD_COUNT)
    }

    fn sync_change_flags(&mut self) {
        self.has_unsaved_changes = true;
        self.validation.has_unsaved_changes = true;
    }
}

impl Default for AddValidationRuleState {
    fn default() -> Self {
        Self::new("default".to_string(), false)
    }
}

impl DataProvider for AddValidationRuleState {
    fn field_count(&self) -> usize {
        Self::INPUT_FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            Self::RULE_NAME_INDEX => {
                if self.set_local {
                    "Private Rule Name"
                } else {
                    "Rule Name"
                }
            }
            Self::DESCRIPTION_INDEX => "Description",
            _ => Self::validation_field_index(index)
                .map(|index| self.validation.field_name(index))
                .unwrap_or(""),
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            Self::RULE_NAME_INDEX => &self.rule_name_input,
            Self::DESCRIPTION_INDEX => &self.description_input,
            _ => Self::validation_field_index(index)
                .map(|index| self.validation.field_value(index))
                .unwrap_or(""),
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            Self::RULE_NAME_INDEX => self.rule_name_input = value,
            Self::DESCRIPTION_INDEX => self.description_input = value,
            _ => {
                let Some(field_index) = Self::validation_field_index(index) else {
                    return;
                };
                self.validation.set_field_value(field_index, value);
            }
        }

        self.sync_change_flags();
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        Self::validation_field_index(field_index)
            .map(|index| self.validation.supports_suggestions(index))
            .unwrap_or(false)
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        Self::validation_field_index(field_index)
            .map(|index| self.validation.suggestion_trigger(index))
            .unwrap_or(SuggestionTrigger::None)
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        Self::validation_field_index(field_index)
            .map(|index| self.validation.fetch_suggestions_sync(index, query))
            .unwrap_or_default()
    }

    fn accept_suggestion(
        &mut self,
        field_index: usize,
        cursor_char: usize,
        suggestion: &SuggestionItem,
        query: &SuggestionQuery,
    ) -> usize {
        let Some(validation_index) = Self::validation_field_index(field_index) else {
            return cursor_char;
        };

        let cursor =
            self.validation
                .accept_suggestion(validation_index, cursor_char, suggestion, query);
        self.sync_change_flags();
        cursor
    }
}
