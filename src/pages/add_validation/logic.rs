use crate::focus_manager::{
    ClientFocusManager, FocusIntent, FocusManagerExt, FocusTarget, Focusable,
};
use crate::pages::add_validation::data::{AddValidationState, ColumnValidationAssignmentSource};
use crate::pages::add_validation::state::{
    ADD_VALIDATION_LIBRARY_SECTION, AddValidationPageState, selected_library_entry_from_picker,
};
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::pages::add_validation_rule_picker::data::{
    RuleTemplate, RuleVisualKind, rule_template_for_visual_kind,
};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Result, anyhow};
use common::proto::komp_ac::table_validation::{
    ApplyValidationSetRequest, CharacterConstraint, CharacterConstraintKind, CharacterLimits,
    CountMode, DisplayMask, FieldValidation, MaskStorageMode, PatternPosition,
    PatternPositionKind, PatternRule, PatternRules, ReplaceTableValidationRequest,
    ValidationRuleDefinition, ValidationSetRuleItem, validation_set_rule_item,
};

#[derive(Debug, Clone)]
pub enum SaveValidationDraft {
    Assignments {
        profile_name: String,
        table_name: String,
        assignments: Vec<ColumnValidationSaveDraft>,
    },
    RemoveStored {
        profile_name: String,
        table_name: String,
        target_column: String,
        remaining_validations: Vec<FieldValidation>,
    },
}

#[derive(Debug, Clone)]
pub enum ColumnValidationSaveDraft {
    GlobalRule {
        target_column: String,
        rule_name: String,
        validation: FieldValidation,
    },
    Set {
        target_column: String,
        set_name: String,
    },
}

#[derive(Debug, Clone)]
pub struct AssignmentRulePreviewData {
    pub template: &'static RuleTemplate,
    pub draft: AddValidationRuleState,
}

pub fn toggle_library_search(
    page: &mut AddValidationPageState,
    orchestrator: &mut ClientFocusManager,
) {
    if matches!(orchestrator.current_target(), Some(FocusTarget::Picker)) {
        orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
        return;
    }

    let picker = page.build_library_picker();
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_picker(picker));
}

pub fn select_library_search_result(
    page: &mut AddValidationPageState,
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
) {
    let selected_entry = orchestrator
        .with_picker(selected_library_entry_from_picker)
        .flatten();

    let Some(entry) = selected_entry else {
        state.interaction.command_message = crate::tr!("status-nothing-selected-assignment");
        return;
    };

    let applied = page.apply_library_entry(entry);
    let item = page.focus_library_entry(entry).unwrap_or(0);
    orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
    orchestrator.apply_client_focus_intent(crate::focus_manager::register_page_and_enter_section(
        page.focus_targets(),
        ADD_VALIDATION_LIBRARY_SECTION,
        page.library_item_count(),
        item,
    ));
    if !applied {
        state.interaction.command_message = if page.selected_column_has_stored_validation() {
            crate::tr!("status-remove-stored-first")
        } else {
            crate::tr!("status-select-column-first")
        };
    }
}

impl TryFrom<&AddValidationState> for SaveValidationDraft {
    type Error = anyhow::Error;

    fn try_from(value: &AddValidationState) -> Result<Self> {
        let table_name = value
            .selected_table_name
            .clone()
            .ok_or_else(|| anyhow!(crate::tr!("error-no-target-table-name")))?;

        if let Some(target_column) = value.pending_validation_removal.as_deref() {
            if target_column.trim().is_empty() {
                return Err(anyhow!(crate::tr!("error-no-stored-validation-column")));
            }

            if value
                .column_assignments
                .iter()
                .any(|assignment| assignment.dirty)
            {
                return Err(anyhow!(crate::tr!("error-save-clear-pending")));
            }

            if !value
                .table_validations
                .iter()
                .any(|validation| validation.data_key == target_column)
            {
                return Err(anyhow!(
                    "Column '{}' does not have a stored validation to remove.",
                    target_column
                ));
            }

            let remaining_validations = value
                .table_validations
                .iter()
                .filter(|validation| validation.data_key != target_column)
                .cloned()
                .collect();

            return Ok(Self::RemoveStored {
                profile_name: value.profile_name.clone(),
                table_name,
                target_column: target_column.to_string(),
                remaining_validations,
            });
        }

        let mut assignments = Vec::new();
        for assignment in value
            .column_assignments
            .iter()
            .filter(|assignment| assignment.dirty)
        {
            let target_column = assignment.column.trim();
            if target_column.is_empty() {
                return Err(anyhow!(crate::tr!("error-pending-has-no-column")));
            }

            let source = assignment.pending_source.as_ref().ok_or_else(|| {
                anyhow!(crate::tr!(
                    "error-column-no-source",
                    "column" => format!("{}", target_column)
                ))
            })?;

            match source {
                ColumnValidationAssignmentSource::ValidationSet { name, index } => {
                    let set = value
                        .validation_sets
                        .get(*index)
                        .filter(|set| set.name == *name)
                        .ok_or_else(|| {
                            anyhow!(crate::tr!("error-validation-set-unavailable", "name" => format!("{}", name)))
                        })?;

                    assignments.push(ColumnValidationSaveDraft::Set {
                        target_column: target_column.to_string(),
                        set_name: set.name.clone(),
                    });
                }
                ColumnValidationAssignmentSource::GlobalRule { name, index } => {
                    let rule = value
                        .validation_rules
                        .get(*index)
                        .filter(|rule| rule.name == *name)
                        .ok_or_else(|| {
                            anyhow!(crate::tr!("error-global-rule-unavailable", "name" => format!("{}", name)))
                        })?;
                    let mut validation = rule.validation.clone().ok_or_else(|| {
                        anyhow!(crate::tr!(
                            "error-selected-global-rule-no-payload",
                            "name" => rule.name.clone()
                        ))
                    })?;
                    validation.data_key = target_column.to_string();

                    assignments.push(ColumnValidationSaveDraft::GlobalRule {
                        target_column: target_column.to_string(),
                        rule_name: rule.name.clone(),
                        validation,
                    });
                }
            }
        }

        if assignments.is_empty() {
            return Err(anyhow!(crate::tr!("error-assign-one-column")));
        }

        Ok(Self::Assignments {
            profile_name: value.profile_name.clone(),
            table_name,
            assignments,
        })
    }
}

fn parse_bool(value: &str, default: bool) -> Result<bool> {
    match value.trim().to_lowercase().as_str() {
        "" => Ok(default),
        "yes" | "true" | "1" | "on" => Ok(true),
        "no" | "false" | "0" | "off" => Ok(false),
        other => Err(anyhow!(
            crate::tr!("error-invalid-boolean", "value" => format!("{}", other))
        )),
    }
}

fn parse_optional_u32(value: &str, label: &str) -> Result<Option<u32>> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    trimmed.parse::<u32>().map(Some).map_err(|_| {
        anyhow!(crate::tr!("error-must-be-positive-int", "label" => label.to_string()))
    })
}

fn parse_csv_values(value: &str) -> Vec<String> {
    value
        .split([',', '\n'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn longest_value_len(values: &[String]) -> Option<u32> {
    values
        .iter()
        .map(|value| value.chars().count() as u32)
        .max()
}

fn parse_count_mode(value: &str) -> Result<CountMode> {
    match value.trim().to_lowercase().as_str() {
        "" | "chars" => Ok(CountMode::Chars),
        "bytes" => Ok(CountMode::Bytes),
        "display_width" | "display width" => Ok(CountMode::DisplayWidth),
        other => Err(anyhow!(
            crate::tr!("validation-invalid-count-mode", "mode" => other.to_string())
        )),
    }
}

fn parse_character_rule(value: &str) -> Result<Option<CharacterConstraint>> {
    let normalized = value.trim().to_lowercase();
    if normalized.is_empty() || normalized == "none" {
        return Ok(None);
    }

    let mut constraint = CharacterConstraint {
        kind: CharacterConstraintKind::Unspecified as i32,
        exact: None,
        one_of: Vec::new(),
        regex: None,
    };

    match normalized.as_str() {
        "alphabetic" => {
            constraint.kind = CharacterConstraintKind::CharacterConstraintAlphabetic as i32;
        }
        "numeric" => {
            constraint.kind = CharacterConstraintKind::CharacterConstraintNumeric as i32;
        }
        "alphanumeric" => {
            constraint.kind = CharacterConstraintKind::CharacterConstraintAlphanumeric as i32;
        }
        "exact" => {
            constraint.kind = CharacterConstraintKind::CharacterConstraintExact as i32;
        }
        "one_of" => {
            constraint.kind = CharacterConstraintKind::CharacterConstraintOneOf as i32;
        }
        "regex" => {
            constraint.kind = CharacterConstraintKind::CharacterConstraintRegex as i32;
        }
        other => {
            return Err(anyhow!(
                "Invalid character rule '{}'. Use the suggestions list.",
                other
            ));
        }
    }

    Ok(Some(constraint))
}

fn build_pattern_rule(state: &AddValidationState) -> Result<Option<PatternRule>> {
    let Some(mut constraint) = parse_character_rule(&state.character_rule_input)? else {
        return Ok(None);
    };

    match CharacterConstraintKind::try_from(constraint.kind)
        .map_err(|_| anyhow!(crate::tr!("error-unsupported-char-rule")))?
    {
        CharacterConstraintKind::CharacterConstraintExact => {
            let value = state.rule_value_input.trim();
            if value.chars().count() != 1 {
                return Err(anyhow!(crate::tr!("error-rule-value-one-char")));
            }
            constraint.exact = Some(value.to_string());
        }
        CharacterConstraintKind::CharacterConstraintOneOf => {
            let values = parse_csv_values(&state.rule_value_input);
            if values.is_empty() {
                return Err(anyhow!(crate::tr!("error-rule-value-csv")));
            }
            if values.iter().any(|value| value.chars().count() != 1) {
                return Err(anyhow!(crate::tr!("error-one-of-one-char")));
            }
            constraint.one_of = values;
        }
        CharacterConstraintKind::CharacterConstraintRegex => {
            let value = state.rule_value_input.trim();
            if value.is_empty() {
                return Err(anyhow!(crate::tr!("error-rule-value-needs-regex")));
            }
            constraint.regex = Some(value.to_string());
        }
        _ => {}
    }

    let position = match state.rule_scope_input.trim().to_lowercase().as_str() {
        "" | "all_chars" => PatternPosition {
            kind: PatternPositionKind::PatternPositionFrom as i32,
            single: 0,
            start: 0,
            end: 0,
            positions: Vec::new(),
        },
        "first_char" => PatternPosition {
            kind: PatternPositionKind::PatternPositionSingle as i32,
            single: 0,
            start: 0,
            end: 0,
            positions: Vec::new(),
        },
        "custom_range" => {
            let start =
                parse_optional_u32(&state.rule_start_input, &crate::tr!("field-rule-start"))?
                    .ok_or_else(|| anyhow!(crate::tr!("error-rule-start-required")))?;
            let end = parse_optional_u32(&state.rule_end_input, &crate::tr!("field-rule-end"))?
                .ok_or_else(|| anyhow!(crate::tr!("error-rule-end-required")))?;
            if start > end {
                return Err(anyhow!(crate::tr!("error-rule-start-gt-end")));
            }
            PatternPosition {
                kind: PatternPositionKind::PatternPositionRange as i32,
                single: 0,
                start,
                end,
                positions: Vec::new(),
            }
        }
        other => {
            return Err(anyhow!(
                "Invalid Rule Scope '{}'. Use all_chars, first_char, or custom_range.",
                other
            ));
        }
    };

    Ok(Some(PatternRule {
        position: Some(position),
        constraint: Some(constraint),
    }))
}

pub fn build_field_validation(state: &AddValidationState) -> Result<FieldValidation> {
    let required = parse_bool(&state.required_input, false)?;
    let allow_empty = parse_bool(&state.allow_empty_input, false)?;
    let case_insensitive = parse_bool(&state.case_insensitive_input, false)?;
    let external_validation_enabled = parse_bool(&state.external_validation_input, false)?;

    let min = parse_optional_u32(&state.min_length_input, &crate::tr!("field-min-length"))?;
    let explicit_max =
        parse_optional_u32(&state.max_length_input, &crate::tr!("field-max-length"))?;
    let allowed_value_items = parse_csv_values(&state.allowed_values_input);
    let max = explicit_max.or_else(|| longest_value_len(&allowed_value_items));
    if let (Some(min), Some(max)) = (min, max) {
        if min > max {
            return Err(anyhow!(crate::tr!("error-min-gt-max")));
        }
    }

    let limits = if min.is_some() || max.is_some() {
        Some(CharacterLimits {
            min: min.unwrap_or(0),
            max: max.unwrap_or(0),
            warn_at: None,
            count_mode: parse_count_mode(&state.count_mode_input)? as i32,
        })
    } else {
        None
    };

    let pattern = build_pattern_rule(state)?.map(|rule| PatternRules {
        rules: vec![rule],
        description: None,
    });

    let allowed_values = {
        if allowed_value_items.is_empty() {
            None
        } else {
            Some(common::proto::komp_ac::table_validation::AllowedValues {
                values: allowed_value_items,
                allow_empty,
                case_insensitive,
            })
        }
    };

    let mask = if state.mask_pattern_input.trim().is_empty() {
        None
    } else {
        let input_char = state.mask_input_char_input.trim();
        if input_char.chars().count() != 1 {
            return Err(anyhow!(crate::tr!("error-mask-char-one")));
        }
        let storage_mode = match state.mask_storage_input.trim().to_lowercase().as_str() {
            "raw" => MaskStorageMode::Raw,
            "formatted" => MaskStorageMode::Formatted,
            _ => return Err(anyhow!(crate::tr!("error-mask-storage-mode"))),
        };
        Some(DisplayMask {
            pattern: state.mask_pattern_input.trim().to_string(),
            input_char: input_char.to_string(),
            template_char: None,
            storage_mode: Some(storage_mode as i32),
        })
    };

    if !required
        && limits.is_none()
        && pattern.is_none()
        && allowed_values.is_none()
        && !external_validation_enabled
        && mask.is_none()
    {
        return Err(anyhow!(
            "Define at least one validation rule before saving."
        ));
    }

    Ok(FieldValidation {
        data_key: state.target_column.clone(),
        limits,
        pattern,
        allowed_values,
        external_validation_enabled,
        mask,
        required,
        locked: false,
    })
}

pub fn format_preview_text(state: &AddValidationState) -> String {
    let mut lines = vec![
        format!("Preset: {}", state.preset_input.trim()),
        format!("Target Column: {}", state.target_column),
    ];

    if let Some(warning) = &state.load_warning {
        lines.push(format!("Warning: {}", warning));
    }

    match build_field_validation(state) {
        Ok(validation) => {
            lines.push(String::new());
            lines.push(format!("Required: {}", validation.required));
            if let Some(limits) = &validation.limits {
                lines.push(format!(
                    "Length: min={} max={} mode={}",
                    limits.min,
                    limits.max,
                    CountMode::try_from(limits.count_mode)
                        .map(|mode| mode.as_str_name())
                        .unwrap_or("UNKNOWN")
                ));
            } else {
                lines.push("Length: none".to_string());
            }

            if let Some(pattern) = &validation.pattern {
                lines.push(format!("Pattern rules: {}", pattern.rules.len()));
            } else {
                lines.push("Pattern rules: none".to_string());
            }

            if let Some(allowed_values) = &validation.allowed_values {
                lines.push(format!(
                    "Allowed values: {}",
                    allowed_values.values.join(", ")
                ));
            } else {
                lines.push("Allowed values: none".to_string());
            }

            if let Some(mask) = &validation.mask {
                lines.push(format!("Mask: {} ({})", mask.pattern, mask.input_char));
            } else {
                lines.push("Mask: none".to_string());
            }

            lines.push(String::new());
            lines.push("Generated JSON".to_string());
            match serde_json::to_string_pretty(&validation) {
                Ok(json) => lines.push(json),
                Err(error) => lines.push(format!("Failed to render JSON preview: {}", error)),
            }
        }
        Err(error) => {
            lines.push(String::new());
            lines.push(format!("Preview unavailable: {}", error));
        }
    }

    lines.join("\n")
}

pub fn format_stored_validation_text(
    column: Option<&str>,
    validation: Option<&FieldValidation>,
) -> String {
    let mut lines = Vec::new();
    let column = column.unwrap_or("No column");
    lines.push(format!("Column: {}", column));

    let Some(validation) = validation else {
        lines.push(String::new());
        lines.push("No stored validation for this column.".to_string());
        return lines.join("\n");
    };

    lines.push(String::new());
    lines.push(format!("Required: {}", validation.required));

    if let Some(limits) = &validation.limits {
        lines.push(format!(
            "Length: min={} max={} mode={}",
            limits.min,
            limits.max,
            CountMode::try_from(limits.count_mode)
                .map(|mode| mode.as_str_name())
                .unwrap_or("UNKNOWN")
        ));
    } else {
        lines.push("Length: none".to_string());
    }

    if let Some(pattern) = &validation.pattern {
        lines.push(format!("Pattern rules: {}", pattern.rules.len()));
    } else {
        lines.push("Pattern rules: none".to_string());
    }

    if let Some(allowed_values) = &validation.allowed_values {
        lines.push(format!(
            "Allowed values: {}",
            allowed_values.values.join(", ")
        ));
        lines.push(format!(
            "Allowed values options: allow_empty={} case_insensitive={}",
            allowed_values.allow_empty, allowed_values.case_insensitive
        ));
    } else {
        lines.push("Allowed values: none".to_string());
    }

    if let Some(mask) = &validation.mask {
        lines.push(format!("Mask: {} ({})", mask.pattern, mask.input_char));
    } else {
        lines.push("Mask: none".to_string());
    }

    lines.push(format!(
        "External validation: {}",
        validation.external_validation_enabled
    ));

    lines.join("\n")
}

pub fn build_rule_preview_data_for_assignment_rule(
    profile_name: &str,
    rule: &ValidationRuleDefinition,
) -> Result<AssignmentRulePreviewData> {
    let validation = rule.validation.as_ref().ok_or_else(|| {
        anyhow!(crate::tr!("error-global-rule-no-payload", "name" => rule.name.clone()))
    })?;

    build_rule_preview_data(
        profile_name,
        &rule.name,
        rule.description.as_deref(),
        validation,
        false,
    )
}

pub fn build_rule_preview_data_for_stored_validation(
    profile_name: &str,
    validation: &FieldValidation,
) -> Result<AssignmentRulePreviewData> {
    build_rule_preview_data(profile_name, "Stored validation", None, validation, false)
}

pub fn build_rule_preview_data_for_set_item(
    state: &AddValidationState,
    item: &ValidationSetRuleItem,
) -> Result<AssignmentRulePreviewData> {
    let validation = resolve_set_item_validation(state, item)?;
    let rule_name = item
        .name
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| match item.source.as_ref() {
            Some(validation_set_rule_item::Source::GlobalRuleName(rule_name)) => rule_name.clone(),
            Some(validation_set_rule_item::Source::GlobalRuleId(rule_id)) => rule_id.to_string(),
            _ => crate::tr!("common-unnamed"),
        });

    build_rule_preview_data(
        &state.profile_name,
        &rule_name,
        item.description.as_deref(),
        validation,
        true,
    )
}

fn build_rule_preview_data(
    profile_name: &str,
    rule_name: &str,
    description: Option<&str>,
    validation: &FieldValidation,
    set_local: bool,
) -> Result<AssignmentRulePreviewData> {
    let visual_kind = infer_rule_visual_kind(validation);
    let mut rule_state = AddValidationRuleState::new(profile_name.to_string(), set_local, true);
    rule_state.rule_name_input = rule_name.to_string();
    rule_state.description_input = description.unwrap_or_default().to_string();
    rule_state.set_visual_kind(visual_kind);
    let _ = load_state_from_field_validation(&mut rule_state.validation, validation);
    rule_state.has_unsaved_changes = false;
    rule_state.validation.has_unsaved_changes = false;

    Ok(AssignmentRulePreviewData {
        template: rule_template_for_visual_kind(visual_kind),
        draft: rule_state,
    })
}

fn resolve_set_item_validation<'a>(
    state: &'a AddValidationState,
    item: &'a ValidationSetRuleItem,
) -> Result<&'a FieldValidation> {
    match item.source.as_ref() {
        Some(validation_set_rule_item::Source::GlobalRuleName(rule_name)) => state
            .validation_rules
            .iter()
            .find(|rule| rule.name == *rule_name)
            .ok_or_else(|| {
                anyhow!(
                    crate::tr!("error-global-rule-not-loaded", "name" => format!("{}", rule_name))
                )
            })?
            .validation
            .as_ref()
            .ok_or_else(|| {
                anyhow!(
                    crate::tr!("error-global-rule-no-payload", "name" => format!("{}", rule_name))
                )
            }),
        Some(validation_set_rule_item::Source::GlobalRuleId(rule_id)) => state
            .validation_rules
            .iter()
            .find(|rule| rule.id == Some(*rule_id))
            .ok_or_else(|| {
                anyhow!(
                    crate::tr!("error-global-rule-id-not-loaded", "id" => format!("{}", rule_id))
                )
            })?
            .validation
            .as_ref()
            .ok_or_else(|| {
                anyhow!(
                    crate::tr!("error-global-rule-id-no-payload", "id" => format!("{}", rule_id))
                )
            }),
        Some(validation_set_rule_item::Source::InlineValidation(validation)) => Ok(validation),
        None => Err(anyhow!(crate::tr!("error-set-needs-rule-source"))),
    }
}

fn infer_rule_visual_kind(validation: &FieldValidation) -> RuleVisualKind {
    if validation.mask.is_some() {
        return RuleVisualKind::Mask;
    }
    if validation.allowed_values.is_some() {
        return RuleVisualKind::AllowedValues;
    }
    if validation.pattern.is_some() {
        return RuleVisualKind::Character;
    }
    if validation.external_validation_enabled {
        return RuleVisualKind::External;
    }
    if let Some(limits) = &validation.limits {
        if validation.required && limits.min <= 1 && limits.max == 0 {
            return RuleVisualKind::Required;
        }
        return RuleVisualKind::Length;
    }
    if validation.required {
        return RuleVisualKind::Required;
    }

    RuleVisualKind::Required
}

pub fn load_state_from_field_validation(
    state: &mut AddValidationState,
    validation: &FieldValidation,
) -> Option<String> {
    state.reset_builder_fields();
    state.preset_input = "custom".to_string();
    state.required_input = if validation.required { "yes" } else { "no" }.to_string();
    state.external_validation_input = if validation.external_validation_enabled {
        "yes".to_string()
    } else {
        "no".to_string()
    };

    if let Some(limits) = &validation.limits {
        if limits.min > 0 {
            state.min_length_input = limits.min.to_string();
        }
        if limits.max > 0 {
            state.max_length_input = limits.max.to_string();
        }
        state.count_mode_input = CountMode::try_from(limits.count_mode)
            .map(|mode| match mode {
                CountMode::Chars | CountMode::Unspecified => "chars".to_string(),
                CountMode::Bytes => "bytes".to_string(),
                CountMode::DisplayWidth => "display_width".to_string(),
            })
            .unwrap_or_else(|_| "chars".to_string());
    }

    if let Some(allowed_values) = &validation.allowed_values {
        state.allowed_values_input = allowed_values.values.join(", ");
        state.allow_empty_input = if allowed_values.allow_empty {
            "yes".to_string()
        } else {
            "no".to_string()
        };
        state.case_insensitive_input = if allowed_values.case_insensitive {
            "yes".to_string()
        } else {
            "no".to_string()
        };
    }

    if let Some(mask) = &validation.mask {
        state.mask_pattern_input = mask.pattern.clone();
        state.mask_input_char_input = mask.input_char.clone();
        state.mask_storage_input = match mask
            .storage_mode
            .and_then(|mode| MaskStorageMode::try_from(mode).ok())
            .unwrap_or(MaskStorageMode::Raw)
        {
            MaskStorageMode::Raw => "raw".to_string(),
            MaskStorageMode::Formatted => "formatted".to_string(),
        };
    }

    let mut warning = None;

    if let Some(pattern) = &validation.pattern {
        if pattern.rules.len() > 1 {
            warning = Some(crate::tr!("validation-multiple-patterns-warning"));
        }

        if let Some(rule) = pattern.rules.first() {
            if let Some(position) = &rule.position {
                match PatternPositionKind::try_from(position.kind).ok() {
                    Some(PatternPositionKind::PatternPositionFrom) if position.start == 0 => {
                        state.rule_scope_input = "all_chars".to_string();
                    }
                    Some(PatternPositionKind::PatternPositionSingle) if position.single == 0 => {
                        state.rule_scope_input = "first_char".to_string();
                    }
                    Some(PatternPositionKind::PatternPositionRange) => {
                        state.rule_scope_input = "custom_range".to_string();
                        state.rule_start_input = position.start.to_string();
                        state.rule_end_input = position.end.to_string();
                    }
                    _ => {
                        warning = Some(
                            "Loaded pattern position is not directly editable here; values were simplified."
                                .to_string(),
                        );
                    }
                }
            }

            if let Some(constraint) = &rule.constraint {
                match CharacterConstraintKind::try_from(constraint.kind).ok() {
                    Some(CharacterConstraintKind::CharacterConstraintAlphabetic) => {
                        state.character_rule_input = "alphabetic".to_string();
                    }
                    Some(CharacterConstraintKind::CharacterConstraintNumeric) => {
                        state.character_rule_input = "numeric".to_string();
                    }
                    Some(CharacterConstraintKind::CharacterConstraintAlphanumeric) => {
                        state.character_rule_input = "alphanumeric".to_string();
                    }
                    Some(CharacterConstraintKind::CharacterConstraintExact) => {
                        state.character_rule_input = "exact".to_string();
                        state.rule_value_input = constraint.exact.clone().unwrap_or_default();
                    }
                    Some(CharacterConstraintKind::CharacterConstraintOneOf) => {
                        state.character_rule_input = "one_of".to_string();
                        state.rule_value_input = constraint.one_of.join(", ");
                    }
                    Some(CharacterConstraintKind::CharacterConstraintRegex) => {
                        state.character_rule_input = "regex".to_string();
                        state.rule_value_input = constraint.regex.clone().unwrap_or_default();
                    }
                    _ => {
                        warning = Some(
                            "Loaded character rule is not directly editable here; it was simplified."
                                .to_string(),
                        );
                    }
                }
            }
        }
    }

    state.load_warning = warning.clone();
    state.has_unsaved_changes = false;
    warning
}

pub async fn handle_save_validation_action(
    grpc_client: &mut GrpcClient,
    draft: SaveValidationDraft,
) -> Result<String> {
    match draft {
        SaveValidationDraft::Assignments {
            profile_name,
            table_name,
            assignments,
        } => {
            let assignment_count = assignments.len();

            for assignment in assignments {
                match assignment {
                    ColumnValidationSaveDraft::GlobalRule {
                        target_column,
                        rule_name: _,
                        validation,
                    } => {
                        let response = grpc_client
                            .update_field_validation(
                                profile_name.clone(),
                                table_name.clone(),
                                target_column.clone(),
                                validation,
                            )
                            .await?;

                        if !response.success {
                            return Err(anyhow!(
                                "Failed to save column '{}': {}",
                                target_column,
                                response.message
                            ));
                        }
                    }
                    ColumnValidationSaveDraft::Set {
                        target_column,
                        set_name,
                    } => {
                        let response = grpc_client
                            .apply_validation_set(ApplyValidationSetRequest {
                                profile_name: profile_name.clone(),
                                table_name: table_name.clone(),
                                data_key: target_column.clone(),
                                set_name,
                            })
                            .await?;

                        if !response.success {
                            return Err(anyhow!(
                                "Failed to save column '{}': {}",
                                target_column,
                                response.message
                            ));
                        }
                    }
                }
            }

            if assignment_count == 1 {
                Ok("Saved 1 validation assignment.".to_string())
            } else {
                Ok(format!(
                    "Saved {} validation assignments.",
                    assignment_count
                ))
            }
        }
        SaveValidationDraft::RemoveStored {
            profile_name,
            table_name,
            target_column,
            remaining_validations,
        } => {
            let response = grpc_client
                .replace_table_validation(ReplaceTableValidationRequest {
                    profile_name,
                    table_name,
                    fields: remaining_validations,
                })
                .await?;

            if !response.success {
                return Err(anyhow!(crate::tr!(
                    "validation-remove-failed",
                    "column" => target_column.clone(),
                    "error" => response.message.clone()
                )));
            }

            Ok(crate::tr!("validation-removed-stored", "column" => target_column.clone()))
        }
    }
}

pub fn format_assignment_preview_text(state: &AddValidationState) -> String {
    let mut lines = vec![
        format!("Target Column: {}", state.target_column),
        format!(
            "Source: {}",
            if state.use_set_assignment {
                "validation set"
            } else {
                "global rule"
            }
        ),
    ];

    if state.use_set_assignment {
        if let Some(set) = state.selected_set() {
            lines.push(format!("Selected set: {}", set.name));
            if let Some(description) = &set.description {
                lines.push(format!("Description: {}", description));
            }
            lines.push(format!("Rule items: {}", set.rule_items.len()));
            if let Some(resolved) = &set.resolved_validation {
                lines.push(String::new());
                lines.push("Resolved validation".to_string());
                lines.push(format_stored_validation_text(
                    Some(&state.target_column),
                    Some(resolved),
                ));
            }
        } else {
            lines.push("Selected set: none".to_string());
        }
    } else {
        if let Some(rule) = state.selected_rule() {
            lines.push(format!("Selected rule: {}", rule.name));
            if let Some(description) = &rule.description {
                lines.push(format!("Description: {}", description));
            }
            if let Some(validation) = &rule.validation {
                lines.push(String::new());
                lines.push("Rule validation".to_string());
                lines.push(format_stored_validation_text(
                    Some(&state.target_column),
                    Some(validation),
                ));
            }
        } else {
            lines.push("Selected rule: none".to_string());
        }
    }

    lines.join("\n")
}

pub fn handle_save_side_effect(
    draft: AddValidationState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-saving-title"),
        crate::tr!("loading-please-wait"),
    ));

    let save_draft = match SaveValidationDraft::try_from(&draft) {
        Ok(save_draft) => save_draft,
        Err(error) => {
            state.interaction.command_message =
                crate::tr!("status-save-failed", "error" => error.to_string());
            return;
        }
    };

    let sender = state.interaction.save_validation_result_sender.clone();
    let mut grpc_client = grpc.clone();

    tokio::spawn(async move {
        let result = handle_save_validation_action(&mut grpc_client, save_draft).await;
        let _ = sender.send(result).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_state() -> AddValidationState {
        AddValidationState {
            target_column: "psc".to_string(),
            ..AddValidationState::default()
        }
    }

    #[test]
    fn builds_numeric_validation() {
        let mut state = base_state();
        state.required_input = "yes".to_string();
        state.min_length_input = "10".to_string();
        state.max_length_input = "10".to_string();
        state.character_rule_input = "numeric".to_string();

        let validation = build_field_validation(&state).expect("validation should build");

        assert!(validation.required);
        assert_eq!(validation.limits.expect("limits should exist").max, 10);
        assert!(validation.pattern.is_some());
    }

    #[test]
    fn derives_max_length_from_allowed_values() {
        let mut state = base_state();
        state.allowed_values_input = "a, longest, mid".to_string();

        let validation = build_field_validation(&state).expect("validation should build");

        let limits = validation.limits.expect("limits should be derived");
        assert_eq!(limits.min, 0);
        assert_eq!(limits.max, 7);
        assert_eq!(limits.count_mode, CountMode::Chars as i32);
    }

    #[test]
    fn explicit_max_length_overrides_allowed_values_derived_max() {
        let mut state = base_state();
        state.allowed_values_input = "a, longest, mid".to_string();
        state.max_length_input = "20".to_string();

        let validation = build_field_validation(&state).expect("validation should build");

        assert_eq!(validation.limits.expect("limits should exist").max, 20);
    }

    #[test]
    fn builds_and_loads_formatted_mask_storage() {
        let mut state = base_state();
        state.mask_pattern_input = "###/##/##".to_string();
        state.mask_input_char_input = "#".to_string();
        state.mask_storage_input = "formatted".to_string();

        let validation = build_field_validation(&state).expect("validation should build");
        let mask = validation.mask.as_ref().expect("mask should exist");
        assert_eq!(
            mask.storage_mode,
            Some(MaskStorageMode::Formatted as i32)
        );

        let mut loaded = base_state();
        load_state_from_field_validation(&mut loaded, &validation);
        assert_eq!(loaded.mask_storage_input, "formatted");
    }

    #[test]
    fn loads_supported_pattern_rule_back_into_builder() {
        let validation = FieldValidation {
            data_key: "psc".to_string(),
            limits: None,
            pattern: Some(PatternRules {
                rules: vec![PatternRule {
                    position: Some(PatternPosition {
                        kind: PatternPositionKind::PatternPositionRange as i32,
                        single: 0,
                        start: 1,
                        end: 3,
                        positions: Vec::new(),
                    }),
                    constraint: Some(CharacterConstraint {
                        kind: CharacterConstraintKind::CharacterConstraintRegex as i32,
                        exact: None,
                        one_of: Vec::new(),
                        regex: Some("[A-Z]".to_string()),
                    }),
                }],
                description: None,
            }),
            allowed_values: None,
            external_validation_enabled: false,
            mask: None,
            required: false,
            locked: false,
        };

        let mut state = base_state();
        let warning = load_state_from_field_validation(&mut state, &validation);

        assert!(warning.is_none());
        assert_eq!(state.rule_scope_input, "custom_range");
        assert_eq!(state.rule_start_input, "1");
        assert_eq!(state.rule_end_input, "3");
        assert_eq!(state.character_rule_input, "regex");
        assert_eq!(state.rule_value_input, "[A-Z]");
    }
}
