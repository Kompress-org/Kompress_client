mod tests {
    use crate::executor::handler::tests::PageOutcomeExt as _;
    use super::*;
    use common::proto::kompress::table_validation::{
        ValidationRuleDefinition, ValidationSetDefinition,
    };

    fn build_app_state() -> crate::state::app::state::AppState {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (change_password_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_validation_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let (import_tx, _) = tokio::sync::mpsc::channel(1);
        crate::state::app::state::AppState::new(
            login_tx,
            register_tx,
            change_password_tx,
            save_table_tx,
            save_logic_tx,
            save_validation_tx,
            save_form_tx,
            import_tx,
        )
        .expect("app state should build")
    }

    #[test]
    fn library_entries_list_sets_before_rules() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        assert_eq!(
            page.library_entries(),
            vec![
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::ValidationSet,
                    index: 0,
                },
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 0,
                },
            ]
        );
    }

    #[test]
    fn selected_library_entry_from_picker_recovers_entry_metadata() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        let mut picker = page.build_library_picker();
        picker.input_mut().set_text("required");
        picker.refresh_filter();

        assert_eq!(
            selected_library_entry_from_picker(&picker),
            Some(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );
    }

    #[test]
    fn library_picker_supports_bare_set_scope() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        let mut picker = page.build_library_picker();
        picker.input_mut().set_text("%set");
        picker.refresh_filter();

        let labels = picker
            .visible_entries()
            .map(|(_, entry)| entry.label.as_str())
            .collect::<Vec<_>>();

        assert_eq!(labels, vec!["base"]);
    }

    #[test]
    fn toggled_global_rule_is_seeded_into_new_set() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });
        page.start_new_set();

        assert_eq!(page.state().rule_items.len(), 1);
        assert_eq!(page.state().rule_items[0].name.as_deref(), Some("required"));
    }

    #[test]
    fn selecting_library_section_does_not_start_new_set() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::Section(ADD_VALIDATION_SET_SETS_SECTION),
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .expect("selecting library section should succeed");

        assert!(!page.new_set_draft_active);
        assert_eq!(result.routing, tui_pages::ActionRouting::Continue);
        assert!(result.effects.is_empty());
        assert_eq!(page.page_spec().section_item_count(ADD_VALIDATION_SET_SETS_SECTION), Some(1));
    }

    #[test]
    fn library_entry_can_be_focused_from_picker_selection() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        let position = page
            .focus_library_entry(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
            .expect("global rule should be focusable");

        assert_eq!(position, 1);
        assert_eq!(page.library_list_state.selected(), Some(1));
    }

    #[test]
    fn new_set_focus_targets_start_with_one_editor_component() {
        let mut page = AddValidationSetPageState::default();
        page.start_new_set();

        assert_eq!(
            page.page_spec().focus_targets[..2],
            [
                FocusTarget::Component(crate::focus_manager::FORM_EDITOR),
                FocusTarget::Section(ADD_VALIDATION_SET_SETS_SECTION),
            ]
        );
    }

    #[test]
    fn existing_set_with_rules_exposes_preview_section() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut().set_validation_sets(vec![ValidationSetDefinition {
            name: "base".to_string(),
            description: None,
            rule_items: vec![common::proto::kompress::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some("required".to_string()),
                description: None,
                source: Some(
                    common::proto::kompress::table_validation::validation_set_rule_item::Source::InlineValidation(
                        common::proto::kompress::table_validation::FieldValidation {
                            data_key: String::new(),
                            limits: None,
                            pattern: None,
                            allowed_values: None,
                            external_validation_enabled: false,
                            mask: None,
                            required: true,
                            locked: false,
                            required_by: Vec::new(),
                        },
                    ),
                ),
            }],
            resolved_validation: None,
        }]);

        page.apply_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::ValidationSet,
            index: 0,
        });

        assert!(
            page.page_spec().focus_targets
                .contains(&FocusTarget::Section(ADD_VALIDATION_SET_PREVIEW_SECTION))
        );
        assert_eq!(page.preview_rule_list_state.selected(), Some(0));
    }

    #[test]
    fn cancel_in_new_set_dismisses_draft_immediately() {
        let mut page = AddValidationSetPageState::default();
        page.start_new_set();
        page.state_mut().set_name_input = "draft".to_string();

        let result = page
            .handle_button(AddValidationSetButton::Cancel.into())
            .expect("cancel should succeed");

        assert!(result.app_action().is_none());
        assert_eq!(
            result.focus_intent(),
            Some(crate::focus_manager::register_page_and_enter_section(
                page.page_spec(),
                ADD_VALIDATION_SET_SETS_SECTION,
                0,
            ))
        );
        assert!(!page.new_set_draft_active);
    }

    #[test]
    fn new_set_button_is_hidden_in_draft_mode() {
        let mut page = AddValidationSetPageState::default();
        assert!(
            page.visible_buttons()
                .contains(&AddValidationSetButton::NewSet)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::SaveSet)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::PrivateRule)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );
        assert!(
            page.visible_buttons()
                .contains(&AddValidationSetButton::Remove)
        );

        page.start_new_set();

        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::NewSet)
        );
        assert!(
            page.visible_buttons()
                .contains(&AddValidationSetButton::SaveSet)
        );
        assert!(
            page.visible_buttons()
                .contains(&AddValidationSetButton::PrivateRule)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::GlobalRule)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::Remove)
        );
    }

    #[test]
    fn remove_rule_button_is_hidden_in_draft_mode() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });
        page.start_new_set();

        assert_eq!(
            page.visible_buttons(),
            vec![
                AddValidationSetButton::SaveSet,
                AddValidationSetButton::PrivateRule,
                AddValidationSetButton::Cancel,
            ]
        );

        page.selected_draft_rule_index = Some(0);

        assert_eq!(
            page.visible_buttons(),
            vec![
                AddValidationSetButton::SaveSet,
                AddValidationSetButton::PrivateRule,
                AddValidationSetButton::Cancel,
            ]
        );
    }

    #[test]
    fn draft_preview_uses_selected_rule_preview_text() {
        let mut page = AddValidationSetPageState::default();
        page.new_set_draft_active = true;
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: Some(common::proto::kompress::table_validation::FieldValidation {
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
            }]);
        page.state_mut().rule_items = vec![common::proto::kompress::table_validation::ValidationSetRuleItem {
            position: 0,
            name: Some("required".to_string()),
            description: Some("must exist".to_string()),
            source: Some(
                common::proto::kompress::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                    "required".to_string(),
                ),
            ),
        }];
        page.draft_rule_list_state.select(Some(0));

        let preview = page.preview_text();

        assert_eq!(
            page.preview_title(),
            crate::tr!("validation-set-rule-preview-title")
        );
        assert!(preview.contains("Rule name: required"));
        assert!(preview.contains("Inline ValidationSetRuleItem payload"));
        assert!(!preview.contains("Set name:"));
    }

    #[test]
    fn selecting_draft_global_rule_adds_and_marks_it() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);
        page.new_set_draft_active = true;
        page.draft_rule_list_state.select(Some(0));

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::SectionItem {
                    section: ADD_VALIDATION_SET_SETS_SECTION,
                    item: 0,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .expect("selecting a draft rule should succeed");

        assert_eq!(page.state().rule_items.len(), 1);
        assert_eq!(page.state().rule_items[0].name.as_deref(), Some("required"));
        assert!(
            page.is_global_rule_entry_in_draft(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );
        assert_eq!(
            result.focus_intent(),
            Some(crate::focus_manager::register_page_and_enter_section(
                page.page_spec(),
                ADD_VALIDATION_SET_SETS_SECTION,
                0,
            ))
        );
        assert_eq!(page.selected_draft_rule_index, None);
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );
    }

    #[test]
    fn picker_toggle_is_available_in_new_set_draft() {
        let mut page = AddValidationSetPageState::default();
        page.start_new_set();

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::Section(ADD_VALIDATION_SET_SETS_SECTION),
                &ResolvedAction::Keybind(KeybindAction::CommandLine(
                    crate::interaction::action::KeybindActionCommand::PickerToggle,
                )),
            )
            .expect("picker toggle should succeed");

        assert!(matches!(
            result.app_action(),
            Some(AppAction::ToggleAddValidationSetLibrarySearch)
        ));
    }

    #[test]
    fn picker_toggle_is_available_outside_global_rules_in_new_set_draft() {
        let mut page = AddValidationSetPageState::default();
        page.start_new_set();

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::Component(crate::focus_manager::FORM_EDITOR),
                &ResolvedAction::Keybind(KeybindAction::CommandLine(
                    crate::interaction::action::KeybindActionCommand::PickerToggle,
                )),
            )
            .expect("picker toggle should succeed");

        assert!(matches!(
            result.app_action(),
            Some(AppAction::ToggleAddValidationSetLibrarySearch)
        ));
    }

    #[test]
    fn draft_picker_contains_only_global_rules() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);
        page.start_new_set();

        let mut picker = page.build_library_picker();
        picker.input_mut().set_text("base");
        picker.refresh_filter();
        assert_eq!(picker.filtered_len(), 0);

        picker.input_mut().set_text("required");
        picker.refresh_filter();
        assert_eq!(
            selected_library_entry_from_picker(&picker),
            Some(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );
    }

    #[test]
    fn draft_global_rules_are_sorted_with_selected_rules_first() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut().set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(0),
                name: "available".to_string(),
                description: None,
                validation: None,
            },
            ValidationRuleDefinition {
                id: Some(1),
                name: "selected".to_string(),
                description: None,
                validation: None,
            },
        ]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 1,
        });
        page.start_new_set();

        assert_eq!(
            page.draft_global_rule_entries(),
            vec![
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 1,
                },
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 0,
                },
            ]
        );
        assert!(
            page.is_global_rule_entry_in_draft(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 1,
            })
        );
    }

    #[test]
    fn adding_draft_global_rule_moves_it_to_selected_group() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut().set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(0),
                name: "available".to_string(),
                description: None,
                validation: None,
            },
            ValidationRuleDefinition {
                id: Some(1),
                name: "picked".to_string(),
                description: None,
                validation: None,
            },
        ]);
        page.start_new_set();

        let position = page
            .add_global_rule_to_draft(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 1,
            })
            .expect("global rule should be added");

        assert_eq!(position, 0);
        assert_eq!(page.state().rule_items.len(), 1);
        assert_eq!(page.state().rule_items[0].name.as_deref(), Some("picked"));
        assert_eq!(page.draft_global_rule_entries()[0].index, 1);
        assert!(page.state().has_unsaved_changes);
    }

    #[test]
    fn selecting_selected_global_rule_removes_it_from_draft() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut().set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(0),
                name: "picked".to_string(),
                description: None,
                validation: None,
            },
            ValidationRuleDefinition {
                id: Some(1),
                name: "available".to_string(),
                description: None,
                validation: None,
            },
        ]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });
        page.start_new_set();

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::SectionItem {
                    section: ADD_VALIDATION_SET_SETS_SECTION,
                    item: 0,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .expect("selecting selected global rule should succeed");

        assert!(page.state().rule_items.is_empty());
        assert!(
            !page.is_global_rule_entry_in_draft(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );
        assert_eq!(
            page.draft_global_rule_entries(),
            vec![
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 0,
                },
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 1,
                },
            ]
        );
        assert_eq!(
            result.focus_intent(),
            Some(crate::focus_manager::register_page_and_enter_section(
                page.page_spec(),
                ADD_VALIDATION_SET_SETS_SECTION,
                0,
            ))
        );
    }

    #[test]
    fn private_rules_are_listed_before_global_rules_in_draft() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "global-required".to_string(),
                description: None,
                validation: None,
            }]);
        page.state_mut().rule_items = vec![common::proto::kompress::table_validation::ValidationSetRuleItem {
            position: 0,
            name: Some("private-required".to_string()),
            description: None,
            source: Some(
                common::proto::kompress::table_validation::validation_set_rule_item::Source::InlineValidation(
                    common::proto::kompress::table_validation::FieldValidation {
                        data_key: String::new(),
                        limits: None,
                        pattern: None,
                        allowed_values: None,
                        external_validation_enabled: false,
                        mask: None,
                        required: true,
                        locked: false,
                        required_by: Vec::new(),
                    },
                ),
            ),
        }];
        page.new_set_draft_active = true;

        assert_eq!(
            page.draft_rule_entries(),
            vec![
                AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index: 0 },
                AddValidationSetDraftRuleEntry::GlobalRule(AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 0,
                }),
            ]
        );
    }

    #[test]
    fn selecting_private_rule_keeps_remove_rule_hidden() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut().rule_items = vec![common::proto::kompress::table_validation::ValidationSetRuleItem {
            position: 0,
            name: Some("private-required".to_string()),
            description: None,
            source: Some(
                common::proto::kompress::table_validation::validation_set_rule_item::Source::InlineValidation(
                    common::proto::kompress::table_validation::FieldValidation {
                        data_key: String::new(),
                        limits: None,
                        pattern: None,
                        allowed_values: None,
                        external_validation_enabled: false,
                        mask: None,
                        required: true,
                        locked: false,
                        required_by: Vec::new(),
                    },
                ),
            ),
        }];
        page.new_set_draft_active = true;

        page.handle_action(
            &build_app_state(),
            &FocusTarget::SectionItem {
                section: ADD_VALIDATION_SET_SETS_SECTION,
                item: 0,
            },
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .expect("selecting private rule should succeed");

        assert_eq!(page.selected_draft_rule_index, None);
        assert!(!page.is_private_rule_selected(0));
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );

        page.handle_action(
            &build_app_state(),
            &FocusTarget::SectionItem {
                section: ADD_VALIDATION_SET_SETS_SECTION,
                item: 0,
            },
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .expect("selecting private rule again should succeed");

        assert!(page.is_private_rule_selected(0));
    }

    #[test]
    fn save_drops_deselected_private_rules() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut().set_name_input = "new-set".to_string();
        page.state_mut().rule_items = vec![
            common::proto::kompress::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some("private-a".to_string()),
                description: None,
                source: Some(
                    common::proto::kompress::table_validation::validation_set_rule_item::Source::InlineValidation(
                        common::proto::kompress::table_validation::FieldValidation {
                            data_key: String::new(),
                            limits: None,
                            pattern: None,
                            allowed_values: None,
                            external_validation_enabled: false,
                            mask: None,
                            required: true,
                            locked: false,
                            required_by: Vec::new(),
                        },
                    ),
                ),
            },
            common::proto::kompress::table_validation::ValidationSetRuleItem {
                position: 1,
                name: Some("private-b".to_string()),
                description: None,
                source: Some(
                    common::proto::kompress::table_validation::validation_set_rule_item::Source::InlineValidation(
                        common::proto::kompress::table_validation::FieldValidation {
                            data_key: String::new(),
                            limits: None,
                            pattern: None,
                            allowed_values: None,
                            external_validation_enabled: false,
                            mask: None,
                            required: true,
                            locked: false,
                            required_by: Vec::new(),
                        },
                    ),
                ),
            },
        ];
        page.new_set_draft_active = true;

        page.handle_action(
            &build_app_state(),
            &FocusTarget::SectionItem {
                section: ADD_VALIDATION_SET_SETS_SECTION,
                item: 0,
            },
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .expect("deselecting private rule should succeed");

        let result = page
            .validate_for_save()
            .expect("save validation should succeed");
        let Some(AppAction::TriggerSaveValidationSet { draft }) = result else {
            panic!("expected save action");
        };

        assert_eq!(draft.rule_items.len(), 1);
        assert_eq!(draft.rule_items[0].name.as_deref(), Some("private-b"));
        assert!(draft.deselected_private_rule_keys.is_empty());
    }

    #[test]
    fn hidden_remove_rule_button_does_not_change_draft() {
        let mut page = AddValidationSetPageState::default();
        page.new_set_draft_active = true;
        page.state_mut().set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: None,
                validation: None,
            },
            ValidationRuleDefinition {
                id: Some(1),
                name: "max-8".to_string(),
                description: None,
                validation: None,
            },
        ]);
        page.state_mut().rule_items = vec![
            common::proto::kompress::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some("required".to_string()),
                description: None,
                source: Some(
                    common::proto::kompress::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        "required".to_string(),
                    ),
                ),
            },
            common::proto::kompress::table_validation::ValidationSetRuleItem {
                position: 1,
                name: Some("max-8".to_string()),
                description: None,
                source: Some(
                    common::proto::kompress::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        "max-8".to_string(),
                    ),
                ),
            },
        ];
        page.draft_rule_list_state.select(Some(0));
        page.selected_draft_rule_index = Some(0);

        let result = page
            .handle_button(AddValidationSetButton::AddGlobalRule.into())
            .expect("hidden remove rule button should be ignored");

        assert_eq!(page.state().rule_items.len(), 2);
        assert_eq!(page.selected_draft_rule_index, Some(0));
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );
        assert!(result.focus_intent().is_none());
    }

    #[test]
    fn remove_button_confirms_checked_validation_set_delete() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::ValidationSet,
            index: 0,
        });

        let result = page
            .handle_button(AddValidationSetButton::Remove.into())
            .expect("remove should succeed");

        assert_eq!(page.state().validation_sets.len(), 1);
        assert_eq!(page.state().validation_set_names, vec!["base"]);
        let Some(AppAction::ConfirmDeleteValidationSetLibraryItems { targets }) = result.app_action()
        else {
            panic!("expected confirm delete validation set action");
        };
        assert_eq!(
            targets,
            vec![AddValidationSetDeleteTarget::ValidationSet {
                name: "base".to_string()
            }]
        );
    }

    #[test]
    fn remove_button_does_not_delete_focused_unchecked_library_item() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.apply_library_entry_by_position(0);

        let result = page
            .handle_button(AddValidationSetButton::Remove.into())
            .expect("remove should succeed");

        assert_eq!(page.state().validation_sets.len(), 1);
        let Some(AppAction::ShowDialog { .. }) = result.app_action() else {
            panic!("expected remove error dialog");
        };
    }

    #[test]
    fn remove_button_confirms_all_checked_library_item_deletes() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: None,
                validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::ValidationSet,
            index: 0,
        });
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });

        let result = page
            .handle_button(AddValidationSetButton::Remove.into())
            .expect("remove should succeed");

        assert_eq!(page.state().validation_sets.len(), 1);
        assert_eq!(page.state().reusable_rules.len(), 1);
        let Some(AppAction::ConfirmDeleteValidationSetLibraryItems { targets }) = result.app_action()
        else {
            panic!("expected confirm delete library items action");
        };
        assert_eq!(
            targets,
            vec![
                AddValidationSetDeleteTarget::ValidationSet {
                    name: "base".to_string()
                },
                AddValidationSetDeleteTarget::GlobalRule {
                    name: "required".to_string()
                },
            ]
        );
    }

    #[test]
    fn remove_button_confirms_checked_global_rule_delete() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut()
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: None,
                validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });

        let result = page
            .handle_button(AddValidationSetButton::Remove.into())
            .expect("remove should succeed");

        assert_eq!(page.state().reusable_rules.len(), 1);
        assert_eq!(page.state().reusable_rule_names, vec!["required"]);
        let Some(AppAction::ConfirmDeleteValidationSetLibraryItems { targets }) = result.app_action()
        else {
            panic!("expected confirm delete validation rule action");
        };
        assert_eq!(
            targets,
            vec![AddValidationSetDeleteTarget::GlobalRule {
                name: "required".to_string()
            }]
        );
    }

    #[test]
    fn save_rejects_conflicting_singleton_rules() {
        let mut page = AddValidationSetPageState::default();
        page.state_mut().set_name_input = "draft".to_string();
        page.state_mut().set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(1),
                name: "min-2".to_string(),
                description: None,
                validation: Some(common::proto::kompress::table_validation::FieldValidation {
                    data_key: String::new(),
                    limits: Some(common::proto::kompress::table_validation::CharacterLimits {
                        min: 2,
                        max: 8,
                        warn_at: None,
                        count_mode: 0,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: false,
                    locked: false,
                    required_by: Vec::new(),
                }),
            },
            ValidationRuleDefinition {
                id: Some(2),
                name: "min-4".to_string(),
                description: None,
                validation: Some(common::proto::kompress::table_validation::FieldValidation {
                    data_key: String::new(),
                    limits: Some(common::proto::kompress::table_validation::CharacterLimits {
                        min: 4,
                        max: 10,
                        warn_at: None,
                        count_mode: 0,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: false,
                    locked: false,
                    required_by: Vec::new(),
                }),
            },
        ]);
        page.state_mut().rule_items = vec![
            common::proto::kompress::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some("min-2".to_string()),
                description: None,
                source: Some(
                    common::proto::kompress::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        "min-2".to_string(),
                    ),
                ),
            },
            common::proto::kompress::table_validation::ValidationSetRuleItem {
                position: 1,
                name: Some("min-4".to_string()),
                description: None,
                source: Some(
                    common::proto::kompress::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        "min-4".to_string(),
                    ),
                ),
            },
        ];

        let result = page
            .validate_for_save()
            .expect("save validation should succeed");
        let Some(AppAction::ShowDialog { message, .. }) = result else {
            panic!("expected save collision dialog");
        };

        assert!(message.contains("conflicting rules"));
        assert!(message.contains("character_limits"));
    }
}
