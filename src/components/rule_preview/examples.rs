fn dynamic_example_lines(
    theme: &Theme,
    visual_kind: RuleVisualKind,
    draft: &AddValidationRuleState,
    show_placeholders: bool,
) -> Vec<Line<'static>> {
    let input_style = theme.app_bg.patch(theme.text);
    let result_style = input_style.patch(theme.styles.info);
    let label_style = input_style;
    let arrow_style = theme.muted;

    dynamic_examples(visual_kind, draft, show_placeholders)
        .into_iter()
        .map(|(label, input, result)| {
            Line::from(vec![
                Span::styled(format!("{}  ", label), label_style),
                Span::styled(input, input_style),
                Span::styled(" -> ", arrow_style),
                Span::styled(result, result_style),
            ])
        })
        .collect()
}

fn dynamic_examples(
    visual_kind: RuleVisualKind,
    draft: &AddValidationRuleState,
    show_placeholders: bool,
) -> Vec<(String, String, String)> {
    match visual_kind {
        RuleVisualKind::Required => {
            let min = if show_placeholders {
                Some(1)
            } else {
                parse_limit(&draft.validation.min_length_input)
            };
            if !show_placeholders
                && draft.validation.required_input.trim().is_empty()
                && min.is_none()
            {
                return Vec::new();
            }
            let mut result = vec![(
                crate::tr!("rp-empty"),
                "<empty>".to_string(),
                if yesish(&draft.validation.required_input) {
                    crate::tr!("rp-blocked-required")
                } else {
                    crate::tr!("rp-passes")
                },
            )];
            if let Some(min) = min {
                result.push((
                    crate::tr!("rp-at-min"),
                    sample_text(min),
                    crate::tr!("rp-passes"),
                ));
            }
            result
        }
        RuleVisualKind::Length => {
            let min = if show_placeholders {
                Some(1)
            } else {
                parse_limit(&draft.validation.min_length_input)
            };
            let max = if show_placeholders {
                Some(10)
            } else {
                parse_limit(&draft.validation.max_length_input)
            };
            let unit = count_mode_suffix(&draft.validation.count_mode_input);
            let mut result = Vec::new();

            if let Some(min) = min {
                let fail_len = min.saturating_sub(1);
                result.push((
                    crate::tr!("rp-too-short"),
                    sample_text(fail_len),
                    crate::tr!("rp-fails-below", "limit" => min.to_string(), "unit" => unit.to_string()),
                ));
                result.push((
                    crate::tr!("rp-at-min"),
                    sample_text(min),
                    crate::tr!("rp-passes"),
                ));
                result.push((
                    crate::tr!("rp-above-min"),
                    sample_text(min.saturating_add(1)),
                    crate::tr!("rp-passes"),
                ));
            }
            if let Some(max) = max {
                if Some(max) != min {
                    result.push((
                        crate::tr!("rp-at-max"),
                        sample_text(max),
                        crate::tr!("rp-passes"),
                    ));
                }
                result.push((
                    crate::tr!("rp-too-long"),
                    sample_text(max.saturating_add(1)),
                    crate::tr!("rp-fails-above", "limit" => max.to_string(), "unit" => unit.to_string()),
                ));
            }

            result
        }
        RuleVisualKind::Character => {
            let Some(rule) = display_or_optional(
                &draft.validation.character_rule_input,
                show_placeholders,
                "none",
            ) else {
                return Vec::new();
            };
            let scope = display_or_optional(
                &draft.validation.rule_scope_input,
                show_placeholders,
                "all_chars",
            )
            .unwrap_or_default();
            character_examples(&rule, &scope, &draft.validation.rule_value_input)
        }
        RuleVisualKind::AllowedValues => {
            let values = allowed_values(draft, show_placeholders);
            if values.is_empty() {
                return Vec::new();
            }
            let mut result = values
                .iter()
                .take(4)
                .map(|value| {
                    (
                        crate::tr!("rp-allowed"),
                        value.clone(),
                        crate::tr!("rp-passes"),
                    )
                })
                .collect::<Vec<_>>();
            result.push((
                crate::tr!("rp-other"),
                "other".to_string(),
                crate::tr!("rp-blocked-not-allowed"),
            ));
            if yesish(&draft.validation.allow_empty_input) {
                result.push((
                    crate::tr!("rp-empty"),
                    "<empty>".to_string(),
                    crate::tr!("rp-passes"),
                ));
            } else {
                result.push((
                    crate::tr!("rp-empty"),
                    "<empty>".to_string(),
                    crate::tr!("rp-blocked"),
                ));
            }
            result
        }
        RuleVisualKind::Mask => {
            let pattern = mask_pattern(draft, show_placeholders);
            if pattern.is_empty() {
                return Vec::new();
            }
            let input_char = mask_input_char(draft, show_placeholders);
            let sample = sample_for_mask(&pattern, input_char);
            let rendered = apply_mask(&pattern, input_char, &sample);
            let short = sample
                .chars()
                .take(sample.chars().count().saturating_sub(1))
                .collect::<String>();
            let overflow = format!("{}9", sample);
            vec![
                (
                    crate::tr!("rp-mask"),
                    pattern,
                    crate::tr!("rp-slot", "char" => input_char.to_string()),
                ),
                (crate::tr!("rp-fits"), sample, rendered),
                (
                    crate::tr!("rp-short"),
                    short,
                    crate::tr!("rp-incomplete-display"),
                ),
                (
                    crate::tr!("rp-overflow"),
                    overflow,
                    crate::tr!("rp-extra-input-ignored"),
                ),
            ]
        }
        RuleVisualKind::External => {
            if !show_placeholders && draft.validation.external_validation_input.trim().is_empty() {
                return Vec::new();
            }
            let enabled = yesish(&draft.validation.external_validation_input);
            let mut result = vec![
                (
                    crate::tr!("rp-check"),
                    "SK1234567890".to_string(),
                    if enabled {
                        crate::tr!("rp-pending-external")
                    } else {
                        crate::tr!("rp-external-disabled")
                    },
                ),
                (
                    crate::tr!("rp-result"),
                    "service response".to_string(),
                    crate::tr!("rp-updates-field"),
                ),
            ];
            if enabled {
                result.push((
                    crate::tr!("rp-unavailable"),
                    "network timeout".to_string(),
                    crate::tr!("rp-stays-pending"),
                ));
                result.push((
                    crate::tr!("rp-rejected"),
                    "service error".to_string(),
                    crate::tr!("rp-blocked"),
                ));
            }
            result
        }
    }
}
