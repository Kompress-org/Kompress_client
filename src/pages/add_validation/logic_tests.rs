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
            required_by: Vec::new(),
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
