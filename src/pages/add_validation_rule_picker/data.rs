use ratatui::widgets::ListState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleVisualKind {
    Required,
    Length,
    Character,
    AllowedValues,
    Mask,
    Formatter,
    External,
}

#[derive(Clone, Debug)]
pub struct RuleExample {
    pub label: &'static str,
    pub input: &'static str,
    pub result: &'static str,
}

#[derive(Clone, Debug)]
pub struct RuleTemplate {
    pub name: &'static str,
    pub menu_hint: &'static str,
    pub summary: &'static str,
    pub details: &'static [&'static str],
    pub examples: &'static [RuleExample],
    pub visual_kind: RuleVisualKind,
}

const REQUIRED_DETAILS: &[&str] = &[
    "Requires a non-empty value.",
    "The form blocks save while the field is empty.",
    "Use this for columns that must always be filled.",
];
const REQUIRED_EXAMPLES: &[RuleExample] = &[
    RuleExample {
        label: "Name",
        input: "<empty>",
        result: "blocked: required",
    },
    RuleExample {
        label: "Name",
        input: "North Branch",
        result: "passes",
    },
];

const LENGTH_DETAILS: &[&str] = &[
    "Sets a minimum and/or maximum character count.",
    "The boundary is shown as the validation box.",
    "Use this for fixed or bounded text fields.",
];
const LENGTH_EXAMPLES: &[RuleExample] = &[
    RuleExample {
        label: "Code",
        input: "12345",
        result: "blocked: needs 10 chars",
    },
    RuleExample {
        label: "Code",
        input: "1234567890",
        result: "passes",
    },
];

const CHARACTER_DETAILS: &[&str] = &[
    "Restricts which characters can be typed.",
    "Supports alphabetic, numeric, alphanumeric, exact, one-of, and regex rules.",
    "Use this when the value shape matters before saving.",
];
const CHARACTER_EXAMPLES: &[RuleExample] = &[
    RuleExample {
        label: "Digits",
        input: "12345",
        result: "passes",
    },
    RuleExample {
        label: "Digits",
        input: "12A45",
        result: "blocked: A is not numeric",
    },
];

const ALLOWED_VALUES_DETAILS: &[&str] = &[
    "Accepts only values from a configured list.",
    "The list can be case-sensitive or case-insensitive.",
    "Use this for statuses, categories, and small controlled vocabularies.",
];
const ALLOWED_VALUES_EXAMPLES: &[RuleExample] = &[
    RuleExample {
        label: "Status",
        input: "paid",
        result: "passes",
    },
    RuleExample {
        label: "Status",
        input: "draft",
        result: "blocked: not allowed",
    },
];

const MASK_DETAILS: &[&str] = &[
    "Uses raw input characters for the # slots.",
    "Adds the pink characters only for display.",
    "The saved value stays clean while the form looks formatted.",
];
const MASK_EXAMPLES: &[RuleExample] = &[
    RuleExample {
        label: "Phone",
        input: "5551234567",
        result: "(555) 123-4567",
    },
    RuleExample {
        label: "Date",
        input: "20260507",
        result: "2026-05-07",
    },
    RuleExample {
        label: "PSC",
        input: "12345",
        result: "123 45",
    },
];

const FORMATTER_DETAILS: &[&str] = &[
    "Applies a named formatter to display the raw value.",
    "Phone, credit card, date, and PSC formatters are available.",
    "Use this when formatting is reusable across fields.",
];
const FORMATTER_EXAMPLES: &[RuleExample] = &[
    RuleExample {
        label: "PhoneFormatter",
        input: "5551234567",
        result: "(555) 123-4567",
    },
    RuleExample {
        label: "DateFormatter",
        input: "20260507",
        result: "2026/05/07",
    },
];

const EXTERNAL_DETAILS: &[&str] = &[
    "Marks the field for asynchronous validation.",
    "The form can show pending and resolved states.",
    "Use this for values that must be checked outside the local form.",
];
const EXTERNAL_EXAMPLES: &[RuleExample] = &[
    RuleExample {
        label: "VAT ID",
        input: "SK1234567890",
        result: "pending external check",
    },
    RuleExample {
        label: "VAT ID",
        input: "SK1234567890",
        result: "passes after service response",
    },
];

const RULE_TEMPLATES: &[RuleTemplate] = &[
    RuleTemplate {
        name: "Required",
        menu_hint: "non-empty value",
        summary: "Require the user to fill the field before save.",
        details: REQUIRED_DETAILS,
        examples: REQUIRED_EXAMPLES,
        visual_kind: RuleVisualKind::Required,
    },
    RuleTemplate {
        name: "Length",
        menu_hint: "min / max chars",
        summary: "Keep the value inside a configured character range.",
        details: LENGTH_DETAILS,
        examples: LENGTH_EXAMPLES,
        visual_kind: RuleVisualKind::Length,
    },
    RuleTemplate {
        name: "Character Rule",
        menu_hint: "numeric / regex",
        summary: "Allow only the characters that match the configured rule.",
        details: CHARACTER_DETAILS,
        examples: CHARACTER_EXAMPLES,
        visual_kind: RuleVisualKind::Character,
    },
    RuleTemplate {
        name: "Allowed Values",
        menu_hint: "list membership",
        summary: "Accept only configured values from a fixed set.",
        details: ALLOWED_VALUES_DETAILS,
        examples: ALLOWED_VALUES_EXAMPLES,
        visual_kind: RuleVisualKind::AllowedValues,
    },
    RuleTemplate {
        name: "Mask",
        menu_hint: "(###) ###-####",
        summary: "Build a display mask by placing raw input into # slots.",
        details: MASK_DETAILS,
        examples: MASK_EXAMPLES,
        visual_kind: RuleVisualKind::Mask,
    },
    RuleTemplate {
        name: "Formatter",
        menu_hint: "Phone / Date",
        summary: "Format the display value with a reusable formatter.",
        details: FORMATTER_DETAILS,
        examples: FORMATTER_EXAMPLES,
        visual_kind: RuleVisualKind::Formatter,
    },
    RuleTemplate {
        name: "External",
        menu_hint: "async check",
        summary: "Flag the field for an external validation response.",
        details: EXTERNAL_DETAILS,
        examples: EXTERNAL_EXAMPLES,
        visual_kind: RuleVisualKind::External,
    },
];

pub fn rule_templates() -> &'static [RuleTemplate] {
    RULE_TEMPLATES
}

pub fn rule_template_for_visual_kind(visual_kind: RuleVisualKind) -> &'static RuleTemplate {
    RULE_TEMPLATES
        .iter()
        .find(|template| template.visual_kind == visual_kind)
        .unwrap_or(&RULE_TEMPLATES[0])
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
