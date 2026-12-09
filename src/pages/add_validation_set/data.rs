use crate::pages::add_validation::data::AddValidationState;
use common::proto::kompress::table_validation::{
    ValidationRuleDefinition, ValidationSetDefinition, ValidationSetRuleItem,
    validation_set_rule_item,
};
use std::collections::BTreeSet;
use tui_pages::canvas::{DataProvider, SuggestionItem, SuggestionQuery, SuggestionTrigger};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddValidationSetDeleteTarget {
    ValidationSet { name: String },
    GlobalRule { name: String },
}

pub(crate) fn private_rule_key(item: &ValidationSetRuleItem) -> Option<String> {
    let source = item.source.as_ref()?;
    if !matches!(
        source,
        validation_set_rule_item::Source::InlineValidation(_)
    ) {
        return None;
    }

    Some(format!(
        "{}\u{1f}{}\u{1f}{:?}",
        item.name.as_deref().unwrap_or(""),
        item.description.as_deref().unwrap_or(""),
        source
    ))
}

#[derive(Clone, Debug)]
pub struct AddValidationSetState {
    pub profile_name: String,
    pub set_name_input: String,
    pub description_input: String,
    pub source_input: String,
    pub global_rule_name_input: String,
    pub item_name_input: String,
    pub item_description_input: String,
    pub validation: AddValidationState,
    pub rule_items: Vec<ValidationSetRuleItem>,
    pub deselected_private_rule_keys: BTreeSet<String>,
    pub reusable_rules: Vec<ValidationRuleDefinition>,
    pub validation_sets: Vec<ValidationSetDefinition>,
    pub reusable_rule_names: Vec<String>,
    pub validation_set_names: Vec<String>,
    pub loaded_reusable_rules_profile: Option<String>,
    pub loaded_validation_sets_profile: Option<String>,
    pub has_unsaved_changes: bool,
}

impl AddValidationSetState {
    pub const INPUT_FIELD_COUNT: usize = 2;

    pub const SET_NAME_INDEX: usize = 0;
    pub const DESCRIPTION_INDEX: usize = 1;
    pub const GLOBAL_RULE_NAME_INDEX: usize = 2;
    pub const ITEM_NAME_INDEX: usize = 3;
    pub const ITEM_DESCRIPTION_INDEX: usize = 4;

    pub fn new() -> Self {
        let mut validation = AddValidationState::default();
        validation.target_column.clear();

        Self {
            profile_name: String::new(),
            set_name_input: String::new(),
            description_input: String::new(),
            source_input: "global".to_string(),
            global_rule_name_input: String::new(),
            item_name_input: String::new(),
            item_description_input: String::new(),
            validation,
            rule_items: Vec::new(),
            deselected_private_rule_keys: BTreeSet::new(),
            reusable_rules: Vec::new(),
            validation_sets: Vec::new(),
            reusable_rule_names: Vec::new(),
            validation_set_names: Vec::new(),
            loaded_reusable_rules_profile: None,
            loaded_validation_sets_profile: None,
            has_unsaved_changes: false,
        }
    }

    pub fn reset_current_item_fields(&mut self) {
        self.source_input = "global".to_string();
        self.global_rule_name_input.clear();
        self.item_name_input.clear();
        self.item_description_input.clear();
        self.validation.reset_builder_fields();
        self.validation.target_column.clear();
        self.sync_change_flags();
    }

    fn clear_current_item_fields(&mut self) {
        self.source_input = "global".to_string();
        self.global_rule_name_input.clear();
        self.item_name_input.clear();
        self.item_description_input.clear();
        self.validation.reset_builder_fields();
        self.validation.target_column.clear();
    }

    pub fn start_new_set(&mut self) {
        self.set_name_input.clear();
        self.description_input.clear();
        self.rule_items.clear();
        self.deselected_private_rule_keys.clear();
        self.reset_current_item_fields();
    }

    pub fn append_rule_item(&mut self, mut item: ValidationSetRuleItem) {
        item.position = self.rule_items.len() as i32;
        self.rule_items.push(item);
        if let Some(key) = private_rule_key(self.rule_items.last().expect("item was just pushed")) {
            self.deselected_private_rule_keys.remove(&key);
        }
        self.reset_current_item_fields();
    }

    pub fn committed_items_summary(&self) -> Vec<String> {
        self.rule_items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let name = item
                    .name
                    .as_deref()
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or("(unnamed)");
                let source = match item.source.as_ref() {
                    Some(validation_set_rule_item::Source::GlobalRuleName(rule_name)) => {
                        format!("global: {}", rule_name)
                    }
                    Some(validation_set_rule_item::Source::GlobalRuleId(rule_id)) => {
                        format!("global id: {}", rule_id)
                    }
                    Some(validation_set_rule_item::Source::InlineValidation(_)) => {
                        "inline/private".to_string()
                    }
                    None => "missing source".to_string(),
                };

                format!("{}. {} ({})", index + 1, name, source)
            })
            .collect()
    }

    pub fn current_item_is_blank(&self) -> bool {
        self.global_rule_name_input.trim().is_empty()
            && self.item_name_input.trim().is_empty()
            && self.item_description_input.trim().is_empty()
            && self.validation.preset_input.trim() == "custom"
            && self.validation.required_input.trim() == "no"
            && self.validation.min_length_input.trim().is_empty()
            && self.validation.max_length_input.trim().is_empty()
            && self.validation.character_rule_input.trim() == "none"
            && self.validation.allowed_values_input.trim().is_empty()
            && self.validation.mask_pattern_input.trim().is_empty()
            && self.validation.external_validation_input.trim() == "no"
    }

    pub fn needs_reusable_rules_fetch(&self) -> bool {
        self.loaded_reusable_rules_profile.as_deref() != Some("")
    }

    pub fn needs_validation_sets_fetch(&self) -> bool {
        self.loaded_validation_sets_profile.as_deref() != Some("")
    }

    pub fn select_existing_set(&mut self, index: usize) {
        let Some(set) = self.validation_sets.get(index).cloned() else {
            return;
        };

        self.set_name_input = set.name;
        self.description_input = set.description.unwrap_or_default();
        self.rule_items = set.rule_items;
        self.clear_current_item_fields();
        self.has_unsaved_changes = false;
        self.validation.has_unsaved_changes = false;
    }

    pub fn select_global_rule_for_item(&mut self, index: usize) {
        let Some(rule) = self.reusable_rules.get(index) else {
            return;
        };

        self.source_input = "global".to_string();
        self.global_rule_name_input = rule.name.clone();
        if self.item_name_input.trim().is_empty() {
            self.item_name_input = rule.name.clone();
        }
        if self.item_description_input.trim().is_empty() {
            self.item_description_input = rule.description.clone().unwrap_or_default();
        }
        self.sync_change_flags();
    }

    pub fn set_reusable_rules(&mut self, rules: Vec<ValidationRuleDefinition>) {
        self.reusable_rule_names = rules.iter().map(|rule| rule.name.clone()).collect();
        self.reusable_rules = rules;
        self.loaded_reusable_rules_profile = Some(String::new());
    }

    pub fn set_validation_sets(&mut self, sets: Vec<ValidationSetDefinition>) {
        self.validation_set_names = sets.iter().map(|set| set.name.clone()).collect();
        self.validation_sets = sets;
        self.loaded_validation_sets_profile = Some(String::new());
    }

    fn sync_change_flags(&mut self) {
        self.has_unsaved_changes = true;
        self.validation.has_unsaved_changes = true;
    }
}

impl Default for AddValidationSetState {
    fn default() -> Self {
        Self::new()
    }
}

impl DataProvider for AddValidationSetState {
    fn field_count(&self) -> usize {
        Self::INPUT_FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        // Locale is fixed at startup, so the localized labels are computed once
        // and stored for the program lifetime (the trait requires `&str`).
        static LABELS: std::sync::OnceLock<[String; 5]> = std::sync::OnceLock::new();
        let labels = LABELS.get_or_init(|| {
            [
                crate::tr!("field-set-name"),
                crate::tr!("field-description"),
                crate::tr!("field-global-rule-name"),
                crate::tr!("field-item-name"),
                crate::tr!("field-item-description"),
            ]
        });
        match index {
            Self::SET_NAME_INDEX => labels[0].as_str(),
            Self::DESCRIPTION_INDEX => labels[1].as_str(),
            Self::GLOBAL_RULE_NAME_INDEX => labels[2].as_str(),
            Self::ITEM_NAME_INDEX => labels[3].as_str(),
            Self::ITEM_DESCRIPTION_INDEX => labels[4].as_str(),
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            Self::SET_NAME_INDEX => &self.set_name_input,
            Self::DESCRIPTION_INDEX => &self.description_input,
            Self::GLOBAL_RULE_NAME_INDEX => &self.global_rule_name_input,
            Self::ITEM_NAME_INDEX => &self.item_name_input,
            Self::ITEM_DESCRIPTION_INDEX => &self.item_description_input,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            Self::SET_NAME_INDEX => self.set_name_input = value,
            Self::DESCRIPTION_INDEX => self.description_input = value,
            Self::GLOBAL_RULE_NAME_INDEX => self.global_rule_name_input = value,
            Self::ITEM_NAME_INDEX => self.item_name_input = value,
            Self::ITEM_DESCRIPTION_INDEX => self.item_description_input = value,
            _ => return,
        }

        self.sync_change_flags();
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        field_index == Self::GLOBAL_RULE_NAME_INDEX
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if field_index == Self::GLOBAL_RULE_NAME_INDEX {
            return SuggestionTrigger::WhenFieldStarts;
        }

        SuggestionTrigger::None
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        if field_index == Self::GLOBAL_RULE_NAME_INDEX {
            let query = query.trim().to_lowercase();
            return self
                .reusable_rule_names
                .iter()
                .filter(|name| query.is_empty() || name.to_lowercase().contains(&query))
                .map(|name| SuggestionItem::new(name.clone(), name.clone()))
                .collect();
        }

        Vec::new()
    }

    fn accept_suggestion(
        &mut self,
        field_index: usize,
        cursor_char: usize,
        suggestion: &SuggestionItem,
        query: &SuggestionQuery,
    ) -> usize {
        if field_index == Self::GLOBAL_RULE_NAME_INDEX {
            self.set_field_value(field_index, suggestion.value_to_store.clone());
            return suggestion.value_to_store.chars().count();
        }

        let _ = query;
        cursor_char
    }
}
