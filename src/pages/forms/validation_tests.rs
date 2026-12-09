mod tests {
    use super::*;
    use common::proto::kompress::table_validation::{
        AllowedValues, CharacterConstraint, CharacterLimits as PbCharacterLimits, PatternPosition,
        PatternRule,
    };

    fn text_field(data_key: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_key.to_string(),
            display_name: data_key.to_string(),
            data_key: data_key.to_string(),
            field_type: common::field_type::FieldType::Text,
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    #[test]
    fn inherited_requirement_marks_canvas_without_changing_explicit_rule() {
        let set = build_form_validation_set(&[text_field("amount")], vec![FieldValidation {
            data_key: "amount".into(),
            required: false,
            required_by: vec!["Total".into()],
            ..Default::default()
        }]);
        assert!(!set.server[0].as_ref().unwrap().required);
        assert!(set.canvas[0].as_ref().unwrap().validate_content("").is_error());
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
            required_by: Vec::new(),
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
            required_by: Vec::new(),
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
            required_by: Vec::new(),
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
            required_by: Vec::new(),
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
            required_by: Vec::new(),
        };
        let set = build_form_validation_set(&form_state.fields, vec![validation]);
        form_state.set_validation_rules(set.canvas, set.server);

        form_state.values[0] = "١".to_string();
        assert!(validate_form_before_save(&form_state).is_err());
    }
}
