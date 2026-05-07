use ratatui::widgets::ListState;

#[derive(Clone, Debug)]
pub struct RuleSample {
    pub field: &'static str,
    pub value: &'static str,
    pub result: &'static str,
    pub valid: bool,
}

#[derive(Clone, Debug)]
pub struct RuleTemplate {
    pub name: &'static str,
    pub preset: &'static str,
    pub summary: &'static str,
    pub details: &'static [&'static str],
    pub samples: &'static [RuleSample],
}

const REQUIRED_TEXT_DETAILS: &[&str] = &[
    "Requires a value.",
    "Adds a minimum length of 1 character.",
    "Empty input is rejected before save.",
];
const REQUIRED_TEXT_SAMPLES: &[RuleSample] = &[
    RuleSample {
        field: "Display name",
        value: "",
        result: "ERR: value is required",
        valid: false,
    },
    RuleSample {
        field: "Display name",
        value: "North Branch",
        result: "OK",
        valid: true,
    },
];

const EXACT_DIGITS_DETAILS: &[&str] = &[
    "Requires exactly 10 characters.",
    "Every character must be numeric.",
    "Useful for IDs that are stored without formatting.",
];
const EXACT_DIGITS_SAMPLES: &[RuleSample] = &[
    RuleSample {
        field: "Tax ID",
        value: "1234567890",
        result: "OK",
        valid: true,
    },
    RuleSample {
        field: "Tax ID",
        value: "12345",
        result: "ERR: shorter than 10 digits",
        valid: false,
    },
    RuleSample {
        field: "Tax ID",
        value: "12345ABCDE",
        result: "ERR: only digits are allowed",
        valid: false,
    },
];

const PHONE_DETAILS: &[&str] = &[
    "Requires exactly 10 numeric characters.",
    "Stores the raw digits.",
    "Displays the value with a phone formatter.",
];
const PHONE_SAMPLES: &[RuleSample] = &[
    RuleSample {
        field: "Phone",
        value: "5551234567",
        result: "OK: displays as (555) 123-4567",
        valid: true,
    },
    RuleSample {
        field: "Phone",
        value: "555-123-4567",
        result: "ERR: submit raw digits only",
        valid: false,
    },
    RuleSample {
        field: "Phone",
        value: "555123",
        result: "ERR: expected 10 digits",
        valid: false,
    },
];

const ENUM_DETAILS: &[&str] = &[
    "Allows only configured values.",
    "Rejects empty input unless allow-empty is enabled.",
    "The default template starts with value_a and value_b.",
];
const ENUM_SAMPLES: &[RuleSample] = &[
    RuleSample {
        field: "Status",
        value: "value_a",
        result: "OK",
        valid: true,
    },
    RuleSample {
        field: "Status",
        value: "value_x",
        result: "ERR: not in allowed values",
        valid: false,
    },
    RuleSample {
        field: "Status",
        value: "",
        result: "ERR: empty value is not allowed",
        valid: false,
    },
];

const RULE_TEMPLATES: &[RuleTemplate] = &[
    RuleTemplate {
        name: "Required text",
        preset: "required_text",
        summary: "A text field must be filled before the form can be saved.",
        details: REQUIRED_TEXT_DETAILS,
        samples: REQUIRED_TEXT_SAMPLES,
    },
    RuleTemplate {
        name: "Exact 10 digits",
        preset: "exact_digits_10",
        summary: "The field accepts a required 10 digit raw value.",
        details: EXACT_DIGITS_DETAILS,
        samples: EXACT_DIGITS_SAMPLES,
    },
    RuleTemplate {
        name: "Phone number",
        preset: "phone_us",
        summary: "The field stores 10 raw digits and displays phone formatting.",
        details: PHONE_DETAILS,
        samples: PHONE_SAMPLES,
    },
    RuleTemplate {
        name: "Allowed values list",
        preset: "enum_list",
        summary: "The field must match one configured value from a list.",
        details: ENUM_DETAILS,
        samples: ENUM_SAMPLES,
    },
];

pub fn rule_templates() -> &'static [RuleTemplate] {
    RULE_TEMPLATES
}

#[derive(Clone, Debug)]
pub struct AddValidationRulePickerState {
    pub profile_name: String,
    pub selected_rule_index: usize,
    pub rule_list_state: ListState,
}

impl AddValidationRulePickerState {
    pub fn new(profile_name: String) -> Self {
        let mut rule_list_state = ListState::default();
        rule_list_state.select(Some(0));

        Self {
            profile_name,
            selected_rule_index: 0,
            rule_list_state,
        }
    }

    pub fn rule_count(&self) -> usize {
        rule_templates().len()
    }

    pub fn select_rule(&mut self, index: usize) {
        let Some(last_index) = self.rule_count().checked_sub(1) else {
            self.selected_rule_index = 0;
            self.rule_list_state.select(None);
            return;
        };

        let selected = index.min(last_index);
        self.selected_rule_index = selected;
        self.rule_list_state.select(Some(selected));
    }

    pub fn selected_rule(&self) -> &'static RuleTemplate {
        &rule_templates()[self.selected_rule_index.min(self.rule_count().saturating_sub(1))]
    }
}

impl Default for AddValidationRulePickerState {
    fn default() -> Self {
        Self::new("default".to_string())
    }
}
