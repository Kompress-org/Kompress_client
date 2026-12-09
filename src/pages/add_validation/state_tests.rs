mod tests {
    use super::*;
    use common::proto::kompress::table_validation::{
        FieldValidation, ValidationRuleDefinition, ValidationSetDefinition, ValidationSetRuleItem,
        validation_set_rule_item,
    };

    fn sample_rule(name: &str) -> ValidationRuleDefinition {
        ValidationRuleDefinition {
            id: None,
            name: name.to_string(),
            description: None,
            validation: Some(FieldValidation {
                data_key: String::new(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
                required_by: Vec::new(),
            }),
        }
    }

    #[test]
    fn assignment_options_do_not_default_to_first_library_entry() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.state.validation_sets = vec![ValidationSetDefinition {
            name: "set-a".to_string(),
            description: None,
            rule_items: vec![ValidationSetRuleItem {
                position: 0,
                name: Some("rule-a".to_string()),
                description: None,
                source: Some(validation_set_rule_item::Source::GlobalRuleName(
                    "rule-a".to_string(),
                )),
            }],
            resolved_validation: None,
        }];
        page.state.validation_rules = vec![sample_rule("rule-a")];

        page.set_assignment_options_loaded();

        assert_eq!(page.applied_library_entry(), None);
        assert_eq!(page.library_list_state.selected(), None);
        assert_eq!(page.preview_rule_list_state.selected(), None);
    }

    #[test]
    fn focus_moving_library_item_does_not_apply_it() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.state.validation_sets = vec![ValidationSetDefinition {
            name: "set-a".to_string(),
            description: None,
            rule_items: vec![ValidationSetRuleItem {
                position: 0,
                name: Some("rule-a".to_string()),
                description: None,
                source: Some(validation_set_rule_item::Source::GlobalRuleName(
                    "rule-a".to_string(),
                )),
            }],
            resolved_validation: None,
        }];
        page.state.validation_rules = vec![sample_rule("rule-a")];
        page.sync_from_focus_query(&FocusQuery {
            current: Some(FocusTarget::SectionItem {
                section: ADD_VALIDATION_LIBRARY_SECTION,
                item: 0,
            }),
        });

        assert_eq!(
            page.focused_library_entry(),
            Some(AddValidationLibraryEntry {
                kind: AddValidationLibraryEntryKind::ValidationSet,
                index: 0,
            })
        );
        assert_eq!(page.applied_library_entry(), None);
    }

    #[test]
    fn library_selection_creates_column_scoped_assignments() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            String::new(),
        );
        page.set_table_context(vec!["first".to_string(), "second".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a"), sample_rule("rule-b")];

        let _ = page.select_column(0);
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));
        let _ = page.select_column(1);
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 1,
        }));

        assert_eq!(
            page.state
                .column_assignments
                .iter()
                .filter(|assignment| assignment.dirty)
                .count(),
            2
        );

        let _ = page.select_column(0);
        assert_eq!(
            page.applied_library_entry(),
            Some(AddValidationLibraryEntry {
                kind: AddValidationLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );

        let draft = crate::pages::add_validation::logic::SaveValidationDraft::try_from(&page.state)
            .expect("dirty assignments should build a save draft");
        let assignment_count = match draft {
            crate::pages::add_validation::logic::SaveValidationDraft::Assignments {
                assignments,
                ..
            } => assignments.len(),
            crate::pages::add_validation::logic::SaveValidationDraft::RemoveStored { .. } => {
                panic!("expected assignment draft")
            }
        };
        assert_eq!(assignment_count, 2);
    }

    #[test]
    fn focusing_column_row_moves_cursor_without_changing_assignment_target() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            String::new(),
        );
        page.set_table_context(vec!["first".to_string(), "second".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a")];

        page.sync_from_focus_query(&FocusQuery {
            current: Some(FocusTarget::SectionItem {
                section: ADD_VALIDATION_COLUMNS_SECTION,
                item: 1,
            }),
        });

        assert!(page.state.target_column.is_empty());
        assert_eq!(page.column_list_state.selected(), Some(1));
        assert!(!page.state.has_unsaved_changes);

        let _ = page.select_column(1);
        assert_eq!(page.state.target_column, "second");

        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));
        assert_eq!(
            page.selected_column_assignment()
                .map(|assignment| assignment.column.as_str()),
            Some("second")
        );
    }

    #[test]
    fn global_rule_selection_keeps_preview_section_focusable() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.state.validation_rules = vec![sample_rule("rule-a")];
        page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        });

        assert_eq!(page.selected_preview_rule_item_count(), 0);
        assert!(
            page.page_spec().focus_targets
                .contains(&FocusTarget::Section(ADD_VALIDATION_PREVIEW_SECTION))
        );
    }

    #[test]
    fn stored_validation_blocks_new_assignment() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(
            vec!["column".to_string()],
            vec![FieldValidation {
                data_key: "column".to_string(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
                required_by: Vec::new(),
            }],
        );
        page.state.validation_rules = vec![sample_rule("rule-a")];

        assert!(!page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));
        assert_eq!(page.applied_library_entry(), None);
    }

    #[test]
    fn remove_draft_excludes_selected_stored_validation() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "first".to_string(),
        );
        page.set_table_context(
            vec!["first".to_string(), "second".to_string()],
            vec![
                FieldValidation {
                    data_key: "first".to_string(),
                    limits: None,
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: true,
                    locked: false,
                    required_by: Vec::new(),
                },
                FieldValidation {
                    data_key: "second".to_string(),
                    limits: None,
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: true,
                    locked: false,
                    required_by: Vec::new(),
                },
            ],
        );
        page.state.pending_validation_removal = Some("first".to_string());

        let draft = crate::pages::add_validation::logic::SaveValidationDraft::try_from(&page.state)
            .expect("stored validation removal should build a save draft");

        match draft {
            crate::pages::add_validation::logic::SaveValidationDraft::RemoveStored {
                target_column,
                remaining_validations,
                ..
            } => {
                assert_eq!(target_column, "first");
                assert_eq!(remaining_validations.len(), 1);
                assert_eq!(remaining_validations[0].data_key, "second");
            }
            _ => panic!("expected remove draft"),
        }
    }

    #[test]
    fn stored_validation_label_matches_library_rule_payload() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(
            vec!["column".to_string()],
            vec![FieldValidation {
                data_key: "column".to_string(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
                required_by: Vec::new(),
            }],
        );
        page.state.validation_rules = vec![sample_rule("rule-a")];

        assert_eq!(
            page.stored_validation_label_for_column("column").as_deref(),
            Some("RULE rule-a")
        );
    }

    #[test]
    fn stored_validation_label_matches_library_set_payload() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(
            vec!["column".to_string()],
            vec![FieldValidation {
                data_key: "column".to_string(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
                required_by: Vec::new(),
            }],
        );
        page.state.validation_sets = vec![ValidationSetDefinition {
            name: "set-a".to_string(),
            description: None,
            rule_items: Vec::new(),
            resolved_validation: Some(FieldValidation {
                data_key: String::new(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
                required_by: Vec::new(),
            }),
        }];

        assert_eq!(
            page.stored_validation_label_for_column("column").as_deref(),
            Some("SET set-a")
        );
    }

    #[test]
    fn deselect_column_clears_column_scoped_preview_state() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(vec!["column".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a")];
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));

        page.deselect_column();

        assert!(page.state.target_column.is_empty());
        assert_eq!(page.state.selected_rule_index, None);
        assert_eq!(page.state.selected_set_index, None);
        assert_eq!(page.column_list_state.selected(), None);
        assert_eq!(page.library_list_state.selected(), None);
        assert_eq!(page.preview_rule_list_state.selected(), None);
    }

    #[test]
    fn saved_assignments_become_stored_validations_locally() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            String::new(),
        );
        page.set_table_context(vec!["first".to_string(), "second".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a")];

        let _ = page.select_column(0);
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));
        let _ = page.select_column(1);
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));

        page.mark_assignments_saved();

        assert_eq!(page.state.table_validations.len(), 2);
        assert!(
            page.state
                .table_validations
                .iter()
                .any(|validation| validation.data_key == "first")
        );
        assert!(
            page.state
                .table_validations
                .iter()
                .any(|validation| validation.data_key == "second")
        );
        assert!(
            page.state
                .column_assignments
                .iter()
                .all(|assignment| { !assignment.dirty && assignment.pending_source.is_none() })
        );
    }

    #[test]
    fn remove_can_clear_unsaved_assignment_for_selected_column() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(vec!["column".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a")];
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));

        assert!(page.clear_selected_column_pending_assignment());

        let assignment = page
            .state
            .column_assignments
            .iter()
            .find(|assignment| assignment.column == "column")
            .expect("assignment should remain tracked");
        assert!(!assignment.dirty);
        assert!(assignment.pending_source.is_none());
        assert!(!page.state.has_unsaved_changes);
        assert_eq!(page.applied_library_entry(), None);
    }
}
