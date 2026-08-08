use super::{FieldDefinition, FormState};

use anyhow::{Result, anyhow};

use tui_pages::canvas::CountMode;

use tui_pages::canvas::{
    CharacterFilter, CharacterLimits, DisplayMask, PatternFilters, PositionFilter, PositionRange,
    ValidationConfig, ValidationConfigBuilder,
};

use common::proto::komp_ac::table_validation::{
    AllowedValues as PbAllowedValues, CharacterConstraint, CharacterConstraintKind,
    CountMode as PbCountMode, DisplayMask as PbDisplayMask, FieldValidation, MaskStorageMode,
    PatternPosition, PatternPositionKind, PatternRules,
};

use regex::Regex;

use std::collections::{HashMap, HashSet};

use std::sync::Arc;

use unicode_width::UnicodeWidthStr;

#[derive(Clone)]
pub struct FormValidationSet {
    pub canvas: Vec<Option<ValidationConfig>>,
    pub server: Vec<Option<FieldValidation>>,
}

pub fn build_form_validation_set(
    fields: &[FieldDefinition],
    validations: Vec<FieldValidation>,
) -> FormValidationSet {
    let mut canvas = vec![None; fields.len()];
    let mut server = vec![None; fields.len()];
    let field_indexes = fields
        .iter()
        .enumerate()
        .map(|(index, field)| (field.data_key.clone(), index))
        .collect::<HashMap<_, _>>();

    for mut validation in validations {
        let Some(&index) = field_indexes.get(&validation.data_key) else {
            tracing::warn!(
                "Ignoring validation for unknown form field '{}'",
                validation.data_key
            );
            continue;
        };

        if fields
            .get(index)
            .and_then(|field| {
                tui_pages::canvas::JiffFieldType::from_logical_type_with_authenticated_user_timezone(
                    &field.data_type,
                )
            })
            .is_some()
            && validation.mask.is_some()
        {
            tracing::warn!(
                "Ignoring display mask for automatic Jiff field '{}'",
                validation.data_key
            );
            validation.mask = None;
        }

        canvas[index] = build_canvas_validation_config(&validation);
        server[index] = Some(validation);
    }

    FormValidationSet { canvas, server }
}

pub fn validate_form_before_save(form_state: &FormState) -> Result<()> {
    for (index, field) in form_state.fields.iter().enumerate() {
        let Some(validation) = form_state.server_validation(index) else {
            continue;
        };

        let raw_value = form_state
            .values
            .get(index)
            .map(String::as_str)
            .unwrap_or("");
        validate_field_value(field, raw_value, validation)?;
    }

    Ok(())
}

fn build_canvas_validation_config(validation: &FieldValidation) -> Option<ValidationConfig> {
    let mut builder = ValidationConfigBuilder::new().with_required(validation.required);
    let mut has_any = validation.required;

    if let Some(limits) = build_canvas_character_limits(validation) {
        builder = builder.with_character_limits(limits);
        has_any = true;
    }

    if let Some(pattern_filters) = build_canvas_pattern_filters(validation.pattern.as_ref()) {
        builder = builder.with_pattern_filters(pattern_filters);
        has_any = true;
    }

    if let Some(allowed_values) = validation.allowed_values.as_ref() {
        builder = build_allowed_values(builder, allowed_values, validation.required);
        has_any = true;
    }

    if validation.external_validation_enabled {
        builder = builder.with_external_validation_enabled(true);
        has_any = true;
    }

    if let Some(mask) = build_canvas_display_mask(validation.mask.as_ref()) {
        builder = builder.with_display_mask(mask);
        has_any = true;
    }

    if !has_any {
        return None;
    }

    Some(builder.build())
}

fn build_canvas_character_limits(validation: &FieldValidation) -> Option<CharacterLimits> {
    let limits = validation.limits.as_ref();
    let min = limits
        .and_then(|limits| (limits.min > 0).then_some(limits.min as usize))
        .or_else(|| validation.required.then_some(1));
    let max = limits.and_then(|limits| (limits.max > 0).then_some(limits.max as usize));
    let count_mode = limits
        .map(|limits| map_count_mode(limits.count_mode))
        .unwrap_or(CountMode::Characters);

    let mut character_limits = match (min, max) {
        (Some(min), Some(max)) => Some(CharacterLimits::new_range(min, max)),
        (Some(min), None) => Some(CharacterLimits::new_range(min, usize::MAX)),
        (None, Some(max)) => Some(CharacterLimits::new(max)),
        (None, None) => None,
    }?;

    character_limits = character_limits.with_count_mode(count_mode);
    if let Some(warn_at) = limits
        .and_then(|limits| limits.warn_at)
        .filter(|warn_at| *warn_at > 0)
    {
        character_limits = character_limits.with_warning_threshold(warn_at as usize);
    }
    Some(character_limits)
}

fn build_canvas_pattern_filters(pattern_rules: Option<&PatternRules>) -> Option<PatternFilters> {
    let pattern_rules = pattern_rules?;
    if pattern_rules.rules.is_empty() {
        return None;
    }

    let mut filters = PatternFilters::new();
    let mut added_any = false;

    for rule in &pattern_rules.rules {
        let Some(position) = rule.position.as_ref() else {
            tracing::warn!("Skipping pattern rule without position");
            continue;
        };
        let Some(constraint) = rule.constraint.as_ref() else {
            tracing::warn!("Skipping pattern rule without constraint");
            continue;
        };

        let Some(position_range) = build_position_range(position) else {
            tracing::warn!("Skipping invalid pattern position for fetched validation");
            continue;
        };
        let Some(character_filter) = build_character_filter(constraint) else {
            tracing::warn!("Skipping invalid pattern constraint for fetched validation");
            continue;
        };

        filters = filters.add_filter(PositionFilter::new(position_range, character_filter));
        added_any = true;
    }

    added_any.then_some(filters)
}

fn build_position_range(position: &PatternPosition) -> Option<PositionRange> {
    match PatternPositionKind::try_from(position.kind).ok()? {
        PatternPositionKind::Unspecified => None,
        PatternPositionKind::PatternPositionSingle => {
            Some(PositionRange::Single(position.single as usize))
        }
        PatternPositionKind::PatternPositionRange => Some(PositionRange::Range(
            position.start as usize,
            position.end as usize,
        )),
        PatternPositionKind::PatternPositionFrom => {
            Some(PositionRange::From(position.start as usize))
        }
        PatternPositionKind::PatternPositionMultiple => Some(PositionRange::Multiple(
            position
                .positions
                .iter()
                .map(|position| *position as usize)
                .collect(),
        )),
    }
}

fn build_character_filter(constraint: &CharacterConstraint) -> Option<CharacterFilter> {
    match CharacterConstraintKind::try_from(constraint.kind).ok()? {
        CharacterConstraintKind::Unspecified => None,
        CharacterConstraintKind::CharacterConstraintAlphabetic => Some(CharacterFilter::Alphabetic),
        CharacterConstraintKind::CharacterConstraintNumeric => {
            Some(CharacterFilter::Custom(Arc::new(|ch| ch.is_ascii_digit())))
        }
        CharacterConstraintKind::CharacterConstraintAlphanumeric => {
            Some(CharacterFilter::Custom(Arc::new(|ch| {
                ch.is_alphabetic() || ch.is_ascii_digit()
            })))
        }
        CharacterConstraintKind::CharacterConstraintExact => {
            single_character(constraint.exact.as_deref().unwrap_or_default())
                .map(CharacterFilter::Exact)
        }
        CharacterConstraintKind::CharacterConstraintOneOf => {
            let mut chars = Vec::with_capacity(constraint.one_of.len());
            for value in &constraint.one_of {
                chars.push(single_character(value)?);
            }
            Some(CharacterFilter::OneOf(chars))
        }
        CharacterConstraintKind::CharacterConstraintRegex => {
            let regex = Regex::new(constraint.regex.as_deref().unwrap_or_default()).ok()?;
            Some(CharacterFilter::Custom(Arc::new(move |ch| {
                regex.is_match(&ch.to_string())
            })))
        }
    }
}

fn build_allowed_values(
    mut builder: ValidationConfigBuilder,
    allowed_values: &PbAllowedValues,
    required: bool,
) -> ValidationConfigBuilder {
    if allowed_values.case_insensitive {
        builder = builder.with_allowed_values_ci(allowed_values.values.clone());
    } else {
        builder = builder.with_allowed_values(allowed_values.values.clone());
    }

    builder.with_allowed_values_allow_empty(allowed_values.allow_empty && !required)
}

fn build_canvas_display_mask(mask: Option<&PbDisplayMask>) -> Option<DisplayMask> {
    let mask = mask?;
    if mask.pattern.is_empty() {
        return None;
    }

    let input_char = single_character(&mask.input_char)?;
    let storage_mode = mask
        .storage_mode
        .and_then(|mode| MaskStorageMode::try_from(mode).ok())
        .unwrap_or(MaskStorageMode::Raw);
    let display_mask = DisplayMask::new(mask.pattern.clone(), input_char).with_storage_mode(
        match storage_mode {
            MaskStorageMode::Raw => tui_pages::canvas::MaskStorageMode::Raw,
            MaskStorageMode::Formatted => tui_pages::canvas::MaskStorageMode::Formatted,
        },
    );

    let template_char = mask
        .template_char
        .as_deref()
        .and_then(single_character)
        .unwrap_or(' ');

    Some(display_mask.with_template(template_char))
}

fn validate_field_value(
    field: &FieldDefinition,
    raw_value: &str,
    validation: &FieldValidation,
) -> Result<()> {
    // Frontend policy: whitespace-only required input is empty. Server-side
    // validation intentionally checks only for an exactly empty value.
    if raw_value.is_empty() || (validation.required && raw_value.trim().is_empty()) {
        return validate_empty_value(field, validation);
    }

    if !field.data_type.eq_ignore_ascii_case("TEXT") {
        return Ok(());
    }

    if let Some(mask) = validation.mask.as_ref() {
        let compiled_mask = compile_mask(mask)?;
        validate_masked_raw_value(field, raw_value, &compiled_mask)?;
    }

    if let Some(limits) = validation.limits.as_ref() {
        let count = count_text(raw_value, limits.count_mode);

        if limits.min > 0 && count < limits.min as usize {
            return Err(anyhow!(
                "Validation failed for column '{}': value is shorter than the minimum length {}",
                field.data_key,
                limits.min
            ));
        }

        if limits.max > 0 && count > limits.max as usize {
            return Err(anyhow!(
                "Validation failed for column '{}': value exceeds the maximum length {}",
                field.data_key,
                limits.max
            ));
        }
    }

    if let Some(pattern_rules) = validation.pattern.as_ref() {
        validate_pattern_rules(field, raw_value, pattern_rules)?;
    }

    if let Some(allowed_values) = validation.allowed_values.as_ref() {
        let matches = if allowed_values.case_insensitive {
            allowed_values
                .values
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(raw_value))
        } else {
            allowed_values
                .values
                .iter()
                .any(|allowed| allowed == raw_value)
        };

        if !matches {
            return Err(anyhow!(
                "Validation failed for column '{}': value is not one of the allowed options",
                field.data_key
            ));
        }
    }

    Ok(())
}

fn validate_empty_value(field: &FieldDefinition, validation: &FieldValidation) -> Result<()> {
    if validation.required {
        return Err(anyhow!(
            "Validation failed for column '{}': value is required",
            field.data_key
        ));
    }

    if let Some(allowed_values) = validation.allowed_values.as_ref() {
        if !allowed_values.allow_empty {
            return Err(anyhow!(
                "Validation failed for column '{}': empty value is not allowed",
                field.data_key
            ));
        }
    }

    Ok(())
}

fn count_text(text: &str, count_mode: i32) -> usize {
    match PbCountMode::try_from(count_mode).unwrap_or(PbCountMode::Chars) {
        PbCountMode::Unspecified | PbCountMode::Chars => text.chars().count(),
        PbCountMode::Bytes => text.len(),
        PbCountMode::DisplayWidth => text.width(),
    }
}

#[derive(Debug)]
struct CompiledMask {
    raw_slot_count: usize,
    literal_chars: HashSet<char>,
    storage_mode: MaskStorageMode,
}

fn compile_mask(mask: &PbDisplayMask) -> Result<CompiledMask> {
    let input_char = single_character(&mask.input_char)
        .ok_or_else(|| anyhow!("Stored validation mask has invalid input_char"))?;

    let mut raw_slot_count = 0usize;
    let mut literal_chars = HashSet::new();

    for ch in mask.pattern.chars() {
        if ch == input_char {
            raw_slot_count += 1;
        } else {
            literal_chars.insert(ch);
        }
    }

    let storage_mode = mask
        .storage_mode
        .map(MaskStorageMode::try_from)
        .transpose()
        .map_err(|_| anyhow!("Stored validation mask has invalid storage_mode"))?
        .unwrap_or(MaskStorageMode::Raw);

    Ok(CompiledMask {
        raw_slot_count,
        literal_chars,
        storage_mode,
    })
}

fn validate_masked_raw_value(
    field: &FieldDefinition,
    raw_value: &str,
    compiled_mask: &CompiledMask,
) -> Result<()> {
    if raw_value.chars().count() > compiled_mask.raw_slot_count {
        return Err(anyhow!(
            "Validation failed for column '{}': value exceeds mask capacity of {} raw characters",
            field.data_key,
            compiled_mask.raw_slot_count
        ));
    }

    if !matches!(compiled_mask.storage_mode, MaskStorageMode::Formatted)
        && let Some(literal) = raw_value
            .chars()
            .find(|ch| compiled_mask.literal_chars.contains(ch))
    {
        return Err(anyhow!(
            "Validation failed for column '{}': value contains mask literal '{}'; submit the raw value without display separators",
            field.data_key,
            literal
        ));
    }

    Ok(())
}

fn validate_pattern_rules(
    field: &FieldDefinition,
    raw_value: &str,
    pattern_rules: &PatternRules,
) -> Result<()> {
    let raw_chars: Vec<char> = raw_value.chars().collect();

    for rule in &pattern_rules.rules {
        let position = rule
            .position
            .as_ref()
            .ok_or_else(|| anyhow!("Stored validation pattern is missing a position"))?;
        let constraint = rule
            .constraint
            .as_ref()
            .ok_or_else(|| anyhow!("Stored validation pattern is missing a constraint"))?;

        for (index, ch) in raw_chars.iter().copied().enumerate() {
            if !position_matches(index, position)? {
                continue;
            }

            if !constraint_accepts(ch, constraint)? {
                return Err(anyhow!(crate::tr!(
                    "error-validation-char-constraint",
                    "column" => field.data_key.clone(),
                    "char" => ch.to_string(),
                    "position" => index as i64
                )));
            }
        }
    }

    Ok(())
}

fn position_matches(index: usize, position: &PatternPosition) -> Result<bool> {
    Ok(
        match PatternPositionKind::try_from(position.kind)
            .map_err(|_| anyhow!("Stored validation pattern has invalid position kind"))?
        {
            PatternPositionKind::Unspecified => {
                return Err(anyhow!(
                    "Stored validation pattern has unspecified position kind"
                ));
            }
            PatternPositionKind::PatternPositionSingle => index == position.single as usize,
            PatternPositionKind::PatternPositionRange => {
                index >= position.start as usize && index <= position.end as usize
            }
            PatternPositionKind::PatternPositionFrom => index >= position.start as usize,
            PatternPositionKind::PatternPositionMultiple => {
                position.positions.iter().any(|pos| *pos as usize == index)
            }
        },
    )
}

fn constraint_accepts(ch: char, constraint: &CharacterConstraint) -> Result<bool> {
    Ok(
        match CharacterConstraintKind::try_from(constraint.kind)
            .map_err(|_| anyhow!("Stored validation pattern has invalid character constraint"))?
        {
            CharacterConstraintKind::Unspecified => {
                return Err(anyhow!(
                    "Stored validation pattern has unspecified character constraint"
                ));
            }
            CharacterConstraintKind::CharacterConstraintAlphabetic => ch.is_alphabetic(),
            CharacterConstraintKind::CharacterConstraintNumeric => ch.is_ascii_digit(),
            CharacterConstraintKind::CharacterConstraintAlphanumeric => {
                ch.is_alphabetic() || ch.is_ascii_digit()
            }
            CharacterConstraintKind::CharacterConstraintExact => {
                let expected = single_character(constraint.exact.as_deref().unwrap_or_default())
                    .ok_or_else(|| {
                        anyhow!("Stored validation pattern exact constraint is invalid")
                    })?;
                ch == expected
            }
            CharacterConstraintKind::CharacterConstraintOneOf => {
                let allowed = constraint
                    .one_of
                    .iter()
                    .map(|value| {
                        single_character(value).ok_or_else(|| {
                            anyhow!("Stored validation pattern oneOf constraint is invalid")
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                allowed.contains(&ch)
            }
            CharacterConstraintKind::CharacterConstraintRegex => {
                let regex = Regex::new(constraint.regex.as_deref().unwrap_or_default()).map_err(
                    |error| {
                        anyhow!(
                            "Stored validation pattern regex constraint is invalid: {}",
                            error
                        )
                    },
                )?;
                regex.is_match(&ch.to_string())
            }
        },
    )
}

fn map_count_mode(count_mode: i32) -> CountMode {
    match PbCountMode::try_from(count_mode).unwrap_or(PbCountMode::Chars) {
        PbCountMode::Chars | PbCountMode::Unspecified => CountMode::Characters,
        PbCountMode::Bytes => CountMode::Bytes,
        PbCountMode::DisplayWidth => CountMode::DisplayWidth,
    }
}

fn single_character(value: &str) -> Option<char> {
    let mut chars = value.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::table_validation::{
        AllowedValues, CharacterConstraint, CharacterLimits as PbCharacterLimits, PatternPosition,
        PatternRule,
    };

    fn text_field(data_key: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_key.to_string(),
            display_name: data_key.to_string(),
            data_key: data_key.to_string(),
            data_type: "TEXT".to_string(),
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    #[test]
    fn build_validation_set_maps_mask_and_pattern_rules() {
        let validation = FieldValidation {
            data_key: "code".to_string(),
            limits: Some(PbCharacterLimits {
                min: 0,
                max: 3,
                warn_at: None,
                count_mode: PbCountMode::Chars as i32,
            }),
            pattern: Some(PatternRules {
                rules: vec![
                    PatternRule {
                        position: Some(PatternPosition {
                            kind: PatternPositionKind::PatternPositionSingle as i32,
                            single: 0,
                            start: 0,
                            end: 0,
                            positions: Vec::new(),
                        }),
                        constraint: Some(CharacterConstraint {
                            kind: CharacterConstraintKind::CharacterConstraintAlphabetic as i32,
                            exact: None,
                            one_of: Vec::new(),
                            regex: None,
                        }),
                    },
                    PatternRule {
                        position: Some(PatternPosition {
                            kind: PatternPositionKind::PatternPositionSingle as i32,
                            single: 1,
                            start: 0,
                            end: 0,
                            positions: Vec::new(),
                        }),
                        constraint: Some(CharacterConstraint {
                            kind: CharacterConstraintKind::CharacterConstraintNumeric as i32,
                            exact: None,
                            one_of: Vec::new(),
                            regex: None,
                        }),
                    },
                ],
                description: None,
            }),
            allowed_values: None,
            external_validation_enabled: true,
            mask: Some(PbDisplayMask {
                pattern: "n-n-n".to_string(),
                input_char: "n".to_string(),
                template_char: Some("_".to_string()),
                storage_mode: None,
            }),
            required: false,
            locked: false,
        };

        let set = build_form_validation_set(&[text_field("code")], vec![validation]);
        let config = set.canvas[0].as_ref().expect("canvas config");

        assert!(config.display_mask.is_some());
        assert_eq!(
            config
                .display_mask
                .as_ref()
                .expect("display mask")
                .apply_to_display(""),
            "_-_-_"
        );
        assert!(config.pattern_filters.is_some());
        assert!(config.external_validation_enabled);
        assert!(config.validate_char_insertion("", 0, 'A').is_acceptable());
        assert!(config.validate_char_insertion("A", 1, '1').is_acceptable());
        assert!(config.validate_char_insertion("A", 1, 'Č').is_error());
    }

    #[test]
    fn build_validation_set_uses_blank_mask_template_by_default() {
        let validation = FieldValidation {
            data_key: "code".to_string(),
            limits: None,
            pattern: None,
            allowed_values: None,
            external_validation_enabled: false,
            mask: Some(PbDisplayMask {
                pattern: "n-n-n".to_string(),
                input_char: "n".to_string(),
                template_char: None,
                storage_mode: None,
            }),
            required: false,
            locked: false,
        };

        let set = build_form_validation_set(&[text_field("code")], vec![validation]);
        let config = set.canvas[0].as_ref().expect("canvas config");
        let mask = config.display_mask.as_ref().expect("display mask");

        assert_eq!(mask.apply_to_display(""), " - - ");
        assert_eq!(mask.apply_to_display("12"), "1-2- ");
    }

    #[test]
    fn client_populates_constraint_errors_and_advisory_warnings() {
        let validation = FieldValidation {
            data_key: "code".to_string(),
            limits: Some(PbCharacterLimits {
                min: 3,
                max: 10,
                warn_at: Some(8),
                count_mode: PbCountMode::Chars as i32,
            }),
            pattern: None,
            allowed_values: None,
            external_validation_enabled: false,
            mask: None,
            required: false,
            locked: false,
        };

        let set = build_form_validation_set(&[text_field("code")], vec![validation]);
        let config = set.canvas[0].as_ref().expect("canvas config");

        assert!(config.validate_content("hi").is_error());
        assert!(matches!(
            config.validate_content("12345678"),
            tui_pages::canvas::ValidationResult::Warning { .. }
        ));
        assert!(matches!(
            config.validate_content("1234567"),
            tui_pages::canvas::ValidationResult::Valid
        ));
    }

    #[test]
    fn save_validation_enforces_raw_mask_semantics() {
        let mut form_state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![text_field("code")],
        );
        let validation = FieldValidation {
            data_key: "code".to_string(),
            limits: None,
            pattern: None,
            allowed_values: None,
            external_validation_enabled: false,
            mask: Some(PbDisplayMask {
                pattern: "n-n-n".to_string(),
                input_char: "n".to_string(),
                template_char: None,
                storage_mode: None,
            }),
            required: false,
            locked: false,
        };
        let set = build_form_validation_set(&form_state.fields, vec![validation]);
        form_state.set_validation_rules(set.canvas, set.server);

        form_state.values[0] = "123".to_string();
        assert!(validate_form_before_save(&form_state).is_ok());

        form_state.values[0] = "1-2-3".to_string();
        assert!(validate_form_before_save(&form_state).is_err());

        form_state.values[0] = "1234".to_string();
        assert!(validate_form_before_save(&form_state).is_err());

        form_state.values[0] = "12".to_string();
        assert!(validate_form_before_save(&form_state).is_ok());
    }

    #[test]
    fn required_validation_rejects_whitespace_only_values() {
        let mut form_state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![text_field("code")],
        );
        let validation = FieldValidation {
            data_key: "code".to_string(),
            required: true,
            ..Default::default()
        };
        let set = build_form_validation_set(&form_state.fields, vec![validation]);
        form_state.set_validation_rules(set.canvas.clone(), set.server);

        form_state.values[0] = " \t".to_string();
        assert!(validate_form_before_save(&form_state).is_err());
        assert!(
            set.canvas[0]
                .as_ref()
                .is_some_and(|config| config.validate_content(" \t").is_error())
        );
    }

    #[test]
    fn save_validation_uses_ascii_numeric_semantics() {
        let mut form_state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![text_field("code")],
        );
        let validation = FieldValidation {
            data_key: "code".to_string(),
            limits: None,
            pattern: Some(PatternRules {
                rules: vec![PatternRule {
                    position: Some(PatternPosition {
                        kind: PatternPositionKind::PatternPositionSingle as i32,
                        single: 0,
                        start: 0,
                        end: 0,
                        positions: Vec::new(),
                    }),
                    constraint: Some(CharacterConstraint {
                        kind: CharacterConstraintKind::CharacterConstraintNumeric as i32,
                        exact: None,
                        one_of: Vec::new(),
                        regex: None,
                    }),
                }],
                description: None,
            }),
            allowed_values: Some(AllowedValues {
                values: vec!["1".to_string()],
                allow_empty: false,
                case_insensitive: false,
            }),
            external_validation_enabled: false,
            mask: None,
            required: false,
            locked: false,
        };
        let set = build_form_validation_set(&form_state.fields, vec![validation]);
        form_state.set_validation_rules(set.canvas, set.server);

        form_state.values[0] = "١".to_string();
        assert!(validate_form_before_save(&form_state).is_err());
    }
}
