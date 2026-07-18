use crate::pages::add_validation::data::AddValidationState;
use crate::pages::add_validation_rule_picker::data::RuleVisualKind;
use tui_pages::canvas::{DataProvider, SuggestionItem, SuggestionQuery, SuggestionTrigger};

#[derive(Clone, Debug)]
pub struct AddValidationRuleState {
    pub profile_name: String,
    pub set_local: bool,
    pub return_to_set: bool,
    pub rule_name_input: String,
    pub description_input: String,
    pub selected_visual_kind: RuleVisualKind,
    pub validation: AddValidationState,
    pub has_unsaved_changes: bool,
}

impl AddValidationRuleState {
    pub const RULE_FIELD_COUNT: usize = 2;
    pub const INPUT_FIELD_COUNT: usize =
        Self::RULE_FIELD_COUNT + AddValidationState::INPUT_FIELD_COUNT;

    pub const RULE_NAME_INDEX: usize = 0;
    pub const DESCRIPTION_INDEX: usize = 1;

    pub fn new(profile_name: String, set_local: bool, return_to_set: bool) -> Self {
        let mut validation = AddValidationState::default();
        validation.target_column.clear();

        Self {
            profile_name,
            set_local,
            return_to_set,
            rule_name_input: String::new(),
            description_input: String::new(),
            selected_visual_kind: RuleVisualKind::Required,
            validation,
            has_unsaved_changes: false,
        }
    }

    pub fn set_visual_kind(&mut self, visual_kind: RuleVisualKind) {
        self.selected_visual_kind = visual_kind;
        self.sync_change_flags();
    }

    fn visible_validation_fields(&self) -> &'static [usize] {
        match self.selected_visual_kind {
            RuleVisualKind::Required => &[
                AddValidationState::REQUIRED_INDEX,
                AddValidationState::MIN_LENGTH_INDEX,
            ],
            RuleVisualKind::Length => &[
                AddValidationState::MIN_LENGTH_INDEX,
                AddValidationState::MAX_LENGTH_INDEX,
                AddValidationState::COUNT_MODE_INDEX,
            ],
            RuleVisualKind::Character => &[
                AddValidationState::CHARACTER_RULE_INDEX,
                AddValidationState::RULE_SCOPE_INDEX,
                AddValidationState::RULE_START_INDEX,
                AddValidationState::RULE_END_INDEX,
                AddValidationState::RULE_VALUE_INDEX,
            ],
            RuleVisualKind::AllowedValues => &[
                AddValidationState::ALLOWED_VALUES_INDEX,
                AddValidationState::ALLOW_EMPTY_INDEX,
                AddValidationState::CASE_INSENSITIVE_INDEX,
            ],
            RuleVisualKind::Mask => &[
                AddValidationState::MASK_PATTERN_INDEX,
                AddValidationState::MASK_INPUT_CHAR_INDEX,
            ],
            RuleVisualKind::External => &[AddValidationState::EXTERNAL_VALIDATION_INDEX],
        }
    }

    fn validation_field_index(&self, index: usize) -> Option<usize> {
        let visible_index = index.checked_sub(Self::RULE_FIELD_COUNT)?;
        self.visible_validation_fields().get(visible_index).copied()
    }

    fn sync_change_flags(&mut self) {
        self.has_unsaved_changes = true;
        self.validation.has_unsaved_changes = true;
    }
}

impl Default for AddValidationRuleState {
    fn default() -> Self {
        Self::new("default".to_string(), false, false)
    }
}

impl DataProvider for AddValidationRuleState {
    fn field_count(&self) -> usize {
        Self::RULE_FIELD_COUNT + self.visible_validation_fields().len()
    }

    fn field_name(&self, index: usize) -> &str {
        // Locale is fixed at startup, so the localized labels are computed once
        // and stored for the program lifetime (the trait requires `&str`).
        static LABELS: std::sync::OnceLock<[String; 2]> = std::sync::OnceLock::new();
        let labels = LABELS.get_or_init(|| {
            [
                crate::tr!("field-rule-name"),
                crate::tr!("field-description"),
            ]
        });
        match index {
            Self::RULE_NAME_INDEX => labels[0].as_str(),
            Self::DESCRIPTION_INDEX => labels[1].as_str(),
            _ => self
                .validation_field_index(index)
                .map(|index| self.validation.field_name(index))
                .unwrap_or(""),
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            Self::RULE_NAME_INDEX => &self.rule_name_input,
            Self::DESCRIPTION_INDEX => &self.description_input,
            _ => self
                .validation_field_index(index)
                .map(|index| self.validation.field_value(index))
                .unwrap_or(""),
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            Self::RULE_NAME_INDEX => self.rule_name_input = value,
            Self::DESCRIPTION_INDEX => self.description_input = value,
            _ => {
                let Some(field_index) = self.validation_field_index(index) else {
                    return;
                };
                self.validation.set_field_value(field_index, value);
            }
        }

        self.sync_change_flags();
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        self.validation_field_index(field_index)
            .map(|index| self.validation.supports_suggestions(index))
            .unwrap_or(false)
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        self.validation_field_index(field_index)
            .map(|index| self.validation.suggestion_trigger(index))
            .unwrap_or(SuggestionTrigger::None)
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        self.validation_field_index(field_index)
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
        let Some(validation_index) = self.validation_field_index(field_index) else {
            return cursor_char;
        };

        let cursor =
            self.validation
                .accept_suggestion(validation_index, cursor_char, suggestion, query);
        self.sync_change_flags();
        cursor
    }
}
