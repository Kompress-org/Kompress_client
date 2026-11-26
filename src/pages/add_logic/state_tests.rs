mod tests {
    use common::field_type::FieldType;
    use crate::executor::handler::tests::PageOutcomeExt as _;
    use super::*;
    fn make_page() -> AddLogicPageState {
        let mut page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
            "total".to_string(),
        );
        page.state_mut().set_table_columns_with_types(
            "invoice",
            vec![
                ("amount".to_string(), FieldType::Numeric),
                ("tax".to_string(), FieldType::Numeric),
            ],
        );
        page.state_mut()
            .set_linked_table_names(vec!["department".to_string()]);
        page.state_mut()
            .set_available_table_names(vec!["department".to_string(), "project".to_string()]);
        page.state_mut()
            .set_table_relationships(std::collections::HashMap::from([
                ("invoice".to_string(), vec!["department".to_string()]),
                ("department".to_string(), Vec::new()),
                ("project".to_string(), vec!["department".to_string()]),
            ]));
        page.sync_script_editor_context_from_state();
        page.enter_script_editor();
        page.enter_script_insert_mode();
        page
    }

    #[test]
    fn preview_focus_is_readonly_until_editor_is_entered() {
        let page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
            "total".to_string(),
        );

        assert_eq!(
            page.input_mode(Some(&page.preview_focus_target())),
            AppMode::Nor
        );
    }

    #[test]
    fn focus_targets_keep_script_preview_as_pane_and_editor_internal() {
        let page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
            "total".to_string(),
        );

        assert_eq!(
            page.page_spec().focus_targets,
            vec![
                FocusTarget::Component(crate::focus_manager::FORM_EDITOR),
                FocusTarget::InternalComponent(SCRIPT_EDITOR),
                FocusTarget::Section(AddLogicSection::ScriptPreview.id()),
                FocusTarget::Button((AddLogicButton::Save).into()),
                FocusTarget::Button((AddLogicButton::Cancel).into()),
                FocusTarget::Button(AddLogicButton::Enforcement.into()),
            ]
        );
    }

    #[test]
    fn script_editor_enters_normal_mode_first_and_tracks_exit_state() {
        let mut page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
            "total".to_string(),
        );

        page.enter_script_editor();
        assert!(page.script_editor_fullscreen);
        assert_eq!(
            page.input_mode(Some(&page.script_editor_focus_target())),
            AppMode::Nor
        );

        page.enter_script_insert_mode();
        assert_eq!(
            page.input_mode(Some(&page.script_editor_focus_target())),
            AppMode::Ins
        );

        let _ = page.script_editor.exit_edit_mode();
        assert_eq!(
            page.input_mode(Some(&page.script_editor_focus_target())),
            AppMode::Nor
        );

        page.exit_script_editor();
        assert!(!page.script_editor_fullscreen);
        assert_eq!(
            page.input_mode(Some(&page.preview_focus_target())),
            AppMode::Nor
        );
    }

    #[test]
    fn blank_script_does_not_offer_suggestions() {
        let mut page = make_page();

        page.script_editor.check_suggestion_trigger();

        assert!(!page.script_editor.is_suggestions_open());
        assert!(page.script_editor.suggestions().is_empty());
    }

    #[test]
    fn at_symbol_triggers_reference_suggestions() {
        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);

        page.script_editor.check_suggestion_trigger();

        assert!(page.script_editor.is_suggestions_open());
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@add(")
        );
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@sub(")
        );
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@amount")
        );
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@department.")
        );
    }

    #[test]
    fn table_prefix_suggests_linked_columns() {
        let mut page = make_page();
        page.state_mut().set_table_columns_with_types(
            "department",
            vec![("bonus".to_string(), FieldType::Int)],
        );
        page.sync_script_editor_context_from_state();

        let script = "@department.bo";
        page.script_editor.set_text(script);
        page.script_editor
            .set_cursor_position(script.chars().count());

        page.script_editor.check_suggestion_trigger();

        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@department.bonus")
        );
        assert!(
            !page
                .script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store.contains("[0]"))
        );
    }

    #[test]
    fn aggregate_suggestions_advance_through_table_column_and_ranked_anchor() {
        let mut page = make_page();
        page.state_mut().set_table_columns_with_types(
            "project",
            vec![
                ("budget".to_string(), FieldType::Numeric),
                ("price".to_string(), FieldType::Money),
                ("approved".to_string(), FieldType::Boolean),
            ],
        );
        page.sync_script_editor_context_from_state();
        page.script_editor.set_text("@sum(".to_string());
        page.script_editor.set_cursor_position(5);
        page.script_editor.check_suggestion_trigger();

        let project = page
            .script_editor
            .suggestions()
            .iter()
            .position(|suggestion| suggestion.value_to_store == "project.")
            .expect("project table should be suggested");
        for _ in 0..project {
            page.script_editor.suggestions_next();
        }
        let _ = page.script_editor.apply_suggestion();
        page.script_editor.check_suggestion_trigger();

        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "budget via ")
        );
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "price via ")
        );
        assert!(
            !page
                .script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "approved via ")
        );
        let _ = page.script_editor.apply_suggestion();
        page.script_editor.check_suggestion_trigger();

        assert_eq!(
            page.script_editor.suggestions()[0].value_to_store,
            "department)"
        );
        let _ = page.script_editor.apply_suggestion();
        assert_eq!(
            page.script_editor.current_text(),
            "@sum(project.budget via department)"
        );
    }

    #[test]
    fn dependency_picker_offers_money_aggregates() {
        let mut page = make_page();
        page.state_mut().set_table_columns_with_types(
            "project",
            vec![("price".to_string(), FieldType::Money)],
        );

        let mut picker = page.build_dependency_picker();
        picker
            .input
            .set_text("%table project %kind aggregate".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert!(picker.rows.entries().iter().any(|entry| {
            entry.fields.iter().any(|field| {
                field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD
                    && field.value == "@sum(project.price via )"
            })
        }));
    }

    #[test]
    fn linked_table_template_places_cursor_after_dot() {
        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);
        page.script_editor.check_suggestion_trigger();

        let template_index = page
            .script_editor
            .suggestions()
            .iter()
            .position(|suggestion| suggestion.value_to_store == "@department.")
            .expect("linked table template should exist");
        for _ in 0..template_index {
            page.script_editor.suggestions_next();
        }

        let _ = page.script_editor.apply_suggestion();
        assert_eq!(page.script_editor.current_text(), "@department.");
        assert_eq!(
            page.script_editor.cursor_position(),
            "@department.".chars().count()
        );
    }

    #[test]
    fn dependency_picker_starts_with_current_columns_except_target() {
        let mut page = make_page();
        page.state_mut().set_table_columns_with_types(
            "invoice",
            vec![
                ("amount".to_string(), FieldType::Numeric),
                ("total".to_string(), FieldType::Numeric),
            ],
        );

        let picker = page.build_dependency_picker();
        let references = picker
            .rows.entries()
            .iter()
            .filter_map(|entry| {
                entry
                    .fields
                    .iter()
                    .find(|field| field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD)
                    .map(|field| field.value.as_str())
            })
            .collect::<Vec<_>>();

        assert!(references.contains(&"@amount"));
        assert!(!references.contains(&"@total"));
        assert!(!references.contains(&"@department."));

        let amount_entry = picker
            .rows.entries()
            .iter()
            .find(|entry| {
                entry.fields.iter().any(|field| {
                    field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD && field.value == "@amount"
                })
            })
            .expect("amount reference entry");
        assert_eq!(amount_entry.label, "amount");
        assert!(
            amount_entry
                .preview_lines
                .iter()
                .any(|line| line == "type      numeric")
        );
    }

    #[test]
    fn dependency_picker_column_scope_tab_completes_selected_column() {
        let page = make_page();
        let mut picker = page.build_dependency_picker();
        picker.input.set_text("%column ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        picker.refresh_filter();

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("amount")
        );
        assert_eq!(picker.input.suggestion_suffix(), Some("amount"));

        let outcome = picker.autocomplete_selected();

        assert_eq!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled);
        assert_eq!(picker.input.text(), "%column amount");

        picker.input.set_text("%column amount ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert_eq!(
            AddLogicPageState::selected_dependency_reference(&picker).as_deref(),
            Some("@amount")
        );
    }

    #[test]
    fn dependency_picker_table_scope_switches_to_tables_then_columns() {
        let mut page = make_page();
        page.state_mut().set_table_columns_with_types(
            "department",
            vec![("bonus".to_string(), FieldType::Int)],
        );

        let mut picker = page.build_dependency_picker();
        picker.input.set_text("%table ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);

        assert!(
            picker
                .rows.entries()
                .iter()
                .any(|entry| entry.label == "department")
        );
        assert!(
            picker
                .rows.entries()
                .iter()
                .any(|entry| entry.label == "project")
        );

        picker.input.set_text("%table department".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert!(
            picker
                .rows.entries()
                .iter()
                .any(|entry| entry.label == "department")
        );
        assert!(!picker.rows.entries().iter().any(|entry| {
            entry.fields.iter().any(|field| {
                field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD && field.value == "@department.bonus"
            })
        }));

        picker.input.set_text("%table department ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert_eq!(picker.input.suggestion_suffix(), Some("bonus"));

        let references = picker
            .rows.entries()
            .iter()
            .filter_map(|entry| {
                entry
                    .fields
                    .iter()
                    .find(|field| field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD)
                    .map(|field| field.value.as_str())
            })
            .collect::<Vec<_>>();

        assert!(references.contains(&"@department.bonus"));
        assert!(!references.contains(&"@department."));
        assert!(!references.contains(&"@department.bonus[0]"));

        let bonus_entry = picker
            .rows.entries()
            .iter()
            .find(|entry| {
                entry.fields.iter().any(|field| {
                    field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD
                        && field.value == "@department.bonus"
                })
            })
            .expect("department bonus reference entry");
        assert_eq!(bonus_entry.label, "bonus");
        assert!(
            bonus_entry
                .preview_lines
                .iter()
                .any(|line| line == "type      int")
        );

        picker
            .input
            .set_text("%table department bonus ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert!(picker.rows.entries().is_empty());
        assert_eq!(picker.input.suggestion_suffix(), None);
        assert_eq!(
            AddLogicPageState::selected_dependency_reference(&picker),
            None
        );
    }

    #[test]
    fn insert_script_reference_writes_at_cursor_and_marks_changed() {
        let mut page = make_page();
        page.script_editor.set_text("(+  )");
        page.script_editor.set_cursor_position(3);
        page.state_mut().has_unsaved_changes = false;

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+ @amount )");
        assert_eq!(page.script_editor.cursor_position(), 10);
        assert!(page.state().has_unsaved_changes);
        assert_eq!(page.state().script_content, "(+ @amount )");
    }

    #[test]
    fn insert_script_reference_adds_leading_space_after_non_space() {
        let mut page = make_page();
        page.script_editor.set_text("(+".to_string());
        page.script_editor.set_cursor_position(2);

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+ @amount");
        assert_eq!(page.script_editor.cursor_position(), 10);
    }

    #[test]
    fn insert_script_reference_appends_after_current_last_character() {
        let mut page = make_page();
        page.script_editor.set_text("(+".to_string());
        page.script_editor.set_cursor_position(1);

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+ @amount");
        assert_eq!(page.script_editor.cursor_position(), 10);
    }

    #[test]
    fn insert_script_reference_adds_trailing_space_before_non_space() {
        let mut page = make_page();
        page.script_editor.set_text("(+ )");
        page.script_editor.set_cursor_position(3);

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+ @amount )");
        assert_eq!(page.script_editor.cursor_position(), 11);
    }

    #[test]
    fn insert_script_reference_adds_both_spaces_between_non_spaces() {
        let mut page = make_page();
        page.script_editor.set_text("(+tax)");
        page.script_editor.set_cursor_position(2);

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+tax @amount )");
        assert_eq!(page.script_editor.cursor_position(), 14);
    }

    #[test]
    fn inserting_linked_table_prefix_requests_column_autocomplete() {
        let mut page = make_page();

        page.insert_script_reference("@new_department.");

        assert_eq!(
            page.script_editor
                .data_provider()
                .awaiting_column_autocomplete(),
            Some("new_department".to_string())
        );
    }

    #[test]
    fn select_accepts_script_suggestion_on_internal_editor_focus() {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (change_password_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_validation_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let (import_tx, _) = tokio::sync::mpsc::channel(1);
        let app_state = crate::state::app::state::AppState::new(
            login_tx,
            register_tx,
            change_password_tx,
            save_table_tx,
            save_logic_tx,
            save_validation_tx,
            save_form_tx,
            import_tx,
        )
        .expect("test app state should build");

        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);
        page.script_editor.check_suggestion_trigger();

        let first_suggestion = page
            .script_editor
            .suggestions()
            .first()
            .expect("root reference should have suggestions")
            .value_to_store
            .clone();
        let result = page
            .handle_action(
                &app_state,
                &page.script_editor_focus_target(),
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .expect("select should succeed");

        assert!(result.focus_intent().is_none());
        assert_eq!(page.script_editor.current_text(), first_suggestion);
    }

    #[test]
    fn applying_script_suggestion_closes_dropdown_until_next_trigger() {
        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);
        page.script_editor.check_suggestion_trigger();

        assert!(page.script_editor.is_suggestions_open());
        let _ = page.script_editor.apply_suggestion();
        assert!(!page.script_editor.is_suggestions_open());
        assert!(page.script_editor.suggestions().is_empty());
    }
}
