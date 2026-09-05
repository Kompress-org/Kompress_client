mod tests {
    use super::*;
    use tui_pages::canvas::TextInputEventOutcome;

    fn query_context() -> FormPickerQueryContext {
        FormPickerQueryContext {
            available_columns: vec!["invoice_number".to_string(), "customer_id".to_string()],
            target_links: vec![FormPickerTargetLink {
                column_name: "customer_id".to_string(),
                display_name: "customer".to_string(),
                target_table: "customer".to_string(),
            }],
            columns_by_table: HashMap::from([(
                "customer".to_string(),
                vec![
                    FormPickerColumnOption {
                        display_name: "id".to_string(),
                        search_name: "id".to_string(),
                    },
                    FormPickerColumnOption {
                        display_name: "name".to_string(),
                        search_name: "name".to_string(),
                    },
                    FormPickerColumnOption {
                        display_name: "city".to_string(),
                        search_name: "city".to_string(),
                    },
                ],
            )]),
        }
    }

    fn columns_by_table() -> HashMap<String, Vec<FormPickerColumnOption>> {
        query_context().columns_by_table
    }

    #[test]
    fn search_buffer_filters_combine_with_picker_text_and_preserve_multiword_values() {
        let mut parsed = parse_form_picker_query("invoice %order_by position asc", &query_context());
        apply_picker_field_filters(&mut parsed, &[
            ("city".to_string(), "New York".to_string(), MatchMode::Fuzzy as i32),
            ("customer_id".to_string(), "42".to_string(), MatchMode::Exact as i32),
        ]);
        assert_eq!(parsed.free_query, "invoice");
        assert_eq!(parsed.must.len(), 2);
        assert_eq!(parsed.must[0].query, "New York");
        assert_eq!(parsed.must[1].mode, MatchMode::Exact as i32);
        assert_eq!(parsed.order.direction, SearchOrderDirection::Asc);

        let mut target = parse_form_picker_query("%target customer_id Acme", &query_context());
        apply_picker_field_filters(&mut target, &[("invoice_number".to_string(), "INV".to_string(), MatchMode::Fuzzy as i32)]);
        assert!(target.must.is_empty());
    }

    #[test]
    fn configured_default_order_keeps_current_table_picker_query_empty() {
        let form_state = FormState::new("finance".to_string(), "invoice".to_string(), Vec::new());
        let picker = build_form_picker(
            "finance/invoice",
            &form_state,
            FormPickerSearchScope::CurrentTable,
            Some("row_display_columns asc"),
        );

        assert!(picker.input_ref().text().is_empty());
        assert_eq!(
            picker.form_mode_ref().unwrap().default_order_by.as_deref(),
            Some("row_display_columns asc")
        );
    }

    #[test]
    fn builtin_position_order_keeps_picker_query_empty() {
        let form_state = FormState::new("finance".to_string(), "invoice".to_string(), Vec::new());
        let picker = build_form_picker(
            "finance/invoice",
            &form_state,
            FormPickerSearchScope::CurrentTable,
            None,
        );

        assert!(picker.input_ref().text().is_empty());
    }

    #[test]
    fn form_picker_defaults_to_position_descending() {
        let parsed = parse_form_picker_query("", &query_context());

        assert_eq!(parsed.order.column, "position");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Desc);
        assert!(parsed.order_error.is_none());
    }

    #[test]
    fn configured_default_order_is_applied_without_becoming_explicit() {
        let mut parsed = parse_form_picker_query("", &query_context());

        apply_default_order(&mut parsed, Some("row_display_columns asc"));

        assert_eq!(parsed.order.column, "row_display_columns");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Asc);
        assert!(!parsed.order_explicit);
    }

    #[test]
    fn explicit_order_overrides_configured_default() {
        let mut parsed = parse_form_picker_query("%order_by created_at desc", &query_context());

        apply_default_order(&mut parsed, Some("row_display_columns asc"));

        assert_eq!(parsed.order.column, "created_at");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Desc);
        assert!(parsed.order_explicit);
    }

    #[test]
    fn order_by_is_parsed_without_leaking_into_search_text() {
        let parsed = parse_form_picker_query(
            "%data acme %order_by row_display_columns asc",
            &query_context(),
        );

        assert_eq!(parsed.free_query, "acme");
        assert_eq!(parsed.order.column, "row_display_columns");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Asc);
        assert!(parsed.order_error.is_none());
    }

    #[test]
    fn order_by_rejects_unknown_direction() {
        let parsed = parse_form_picker_query("%order_by created_at sideways", &query_context());

        assert!(
            parsed
                .order_error
                .is_some_and(|error| error.contains("asc or desc"))
        );
    }

    #[test]
    fn order_by_options_include_columns_and_both_directions() {
        let entries = build_order_by_picker_entries("", &query_context());

        assert!(
            entries
                .iter()
                .any(|entry| entry.label == "invoice_number asc")
        );
        assert!(entries.iter().any(|entry| entry.label == "created_at desc"));
        assert!(
            entries
                .iter()
                .any(|entry| entry.label == "row_display_columns asc")
        );
    }

    #[test]
    fn completing_order_by_preserves_other_query_clauses() {
        assert_eq!(
            complete_order_by_query("%data acme %order_by na %column city", "name asc"),
            "%data acme %order_by name asc %column city "
        );
    }

    #[test]
    fn target_scope_switches_search_to_referenced_table() {
        let parsed = parse_form_picker_query("%target customer_id", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert_eq!(parsed.target_column.as_deref(), Some("customer_id"));
        assert!(parsed.must.is_empty());
        assert!(parsed.free_query.is_empty());
    }

    #[test]
    fn target_column_scope_builds_backend_constraint() {
        let parsed = parse_form_picker_query("%target customer_id %name acme", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "name");
        assert_eq!(parsed.must[0].query, "acme");
        assert_eq!(parsed.must[0].mode, MatchMode::Fuzzy as i32);
    }

    #[test]
    fn target_mode_column_data_scope_uses_target_table_columns() {
        let parsed = parse_form_picker_query(
            "%target customer_id %column city bratislava",
            &query_context(),
        );

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "city");
        assert_eq!(parsed.must[0].query, "bratislava");
        assert_eq!(parsed.must[0].mode, MatchMode::Fuzzy as i32);
        assert_eq!(parsed.column_filters, vec!["city"]);
        assert!(parsed.free_query.is_empty());
    }

    #[test]
    fn target_mode_data_scope_searches_target_table_free_text() {
        let parsed = parse_form_picker_query("%target customer_id %data acme", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "acme");
    }

    #[test]
    fn target_mode_numeric_data_scope_searches_all_target_table_text() {
        let parsed = parse_form_picker_query("%target customer_id %data 42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "42");
        assert!(!parsed.target_id_query);
    }

    #[test]
    fn table_mode_numeric_data_scope_searches_all_table_text() {
        let parsed = parse_form_picker_query("%table customer %data 42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "42");
        assert!(!parsed.target_id_query);
    }

    #[test]
    fn colon_number_searches_row_id_without_explicit_scope() {
        let parsed = parse_form_picker_query(":42", &query_context());

        assert!(parsed.free_query.is_empty());
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "id");
        assert_eq!(parsed.must[0].query, "42");
        assert_eq!(parsed.must[0].mode, MatchMode::Exact as i32);
        assert!(parsed.target_id_query);
    }

    #[test]
    fn colon_number_in_table_mode_searches_row_id() {
        let parsed = parse_form_picker_query("%table customer :42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.free_query.is_empty());
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "id");
        assert_eq!(parsed.must[0].query, "42");
        assert_eq!(parsed.must[0].mode, MatchMode::Exact as i32);
        assert!(parsed.target_id_query);
    }

    #[test]
    fn data_scope_keeps_colon_number_as_freeform_search_text() {
        let parsed = parse_form_picker_query("%data :42", &query_context());

        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, ":42");
        assert!(!parsed.target_id_query);
    }

    #[test]
    fn data_scope_keeps_freeform_search_text() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("data", "Acme Bratislava 123 Main Street"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("%data ".to_string());
        picker.refresh_filter();

        assert_eq!(picker.input_ref().suggestion_suffix(), None);

        picker.input_mut().set_text("%data Ac".to_string());
        picker.refresh_filter();

        assert_eq!(picker.input_ref().suggestion_suffix(), None);
        assert_eq!(picker.filtered_len(), 1);
        assert!(!query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));

        assert_eq!(
            picker.autocomplete_selected(),
            TextInputEventOutcome::Ignored
        );
        assert_eq!(picker.input_ref().text(), "%data Ac");
    }

    #[test]
    fn target_mode_plain_text_searches_target_table_free_text() {
        let parsed = parse_form_picker_query("%target customer_id acme", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "acme");
    }

    #[test]
    fn target_column_scope_requests_options_before_search_value() {
        assert!(target_column_scope_needs_options(
            "%target customer_id %column"
        ));
        assert!(target_column_scope_needs_options(
            "%target customer_id %column name"
        ));
        assert!(!target_column_scope_needs_options(
            "%target customer_id %column name "
        ));
        assert!(!target_column_scope_needs_options(
            "%target customer_id %column name acme"
        ));
    }

    #[test]
    fn target_column_scope_after_column_space_is_row_search() {
        let parsed = parse_form_picker_query("%target customer_id %column city ", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.column_filters, vec!["city"]);
        assert!(!target_column_scope_needs_options(
            "%target customer_id %column city "
        ));
    }

    #[test]
    fn bare_number_in_target_mode_searches_target_id() {
        let parsed = parse_form_picker_query("%target customer_id 42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.free_query.is_empty());
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "id");
        assert_eq!(parsed.must[0].query, "42");
        assert_eq!(parsed.must[0].mode, MatchMode::Exact as i32);
    }

    #[test]
    fn picker_entries_include_target_and_content_fields_for_scoped_filtering() {
        let hit = Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"name":"Acme","city":"Bratislava"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::ProfileWide,
            Some("customer_id"),
            false,
            &["city".to_string()],
            &columns_by_table(),
            &hit,
            false,
        );

        assert!(
            entry
                .fields
                .iter()
                .any(|field| field.key == "target" && field.value == "customer_id")
        );
        assert!(
            entry
                .fields
                .iter()
                .any(|field| field.key == "column" && field.value == "city")
        );
        assert!(
            entry
                .fields
                .iter()
                .any(|field| field.key == "name" && field.value == "Acme")
        );
    }

    #[test]
    fn picker_entries_include_bounded_completion_field() {
        let hit = Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"name":"abcdefghijklmnopqrstuvwxyz1234567890"}"#.to_string(),
            table_name: "invoice".to_string(),
            row_display_values: vec!["abcdefghijklmnopqrstuvwxyz1234567890".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::CurrentTable,
            None,
            false,
            &[],
            &HashMap::new(),
            &hit,
            false,
        );
        let completion = entry
            .fields
            .iter()
            .find(|field| field.key == "completion")
            .map(|field| field.value.as_str());

        assert_eq!(completion, Some("abcdefghijklmnopqrstuvwxyz1..."));
    }

    #[test]
    fn position_order_keeps_display_value_and_uses_position_suffix() {
        let hit = Hit {
            id: 8123,
            score: 0.0,
            content_json: r#"{"id":8123,"name":"Acme"}"#.to_string(),
            table_name: "invoice".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: Some(5000),
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::CurrentTable,
            None,
            false,
            &[],
            &HashMap::new(),
            &hit,
            true,
        );

        assert_eq!(entry.label, "Acme:5000");
        assert!(
            entry
                .preview_lines
                .iter()
                .any(|line| line == "position 5000")
        );
    }

    #[test]
    fn completed_order_scope_keeps_returned_rows_visible() {
        let hit = Hit {
            id: 42,
            score: 0.0,
            content_json: r#"{"id":42,"name":"Acme"}"#.to_string(),
            table_name: "invoice".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: Some(1),
            ..Default::default()
        };
        let entries = build_picker_entries(
            "invoice",
            FormPickerSearchScope::CurrentTable,
            None,
            false,
            &[],
            &HashMap::new(),
            &[hit],
            false,
            "name asc",
            0,
        );
        let mut picker = PickerData::with_entries(entries);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker
            .input_mut()
            .set_text("%order_by name asc".to_string());
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
    }

    #[test]
    fn picker_entries_display_public_alias_content_keys() {
        let hit = Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"name":"Acme","city":"Bratislava"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::ProfileWide,
            Some("customer_id"),
            false,
            &["city".to_string()],
            &columns_by_table(),
            &hit,
            false,
        );

        assert!(
            entry
                .fields
                .iter()
                .any(|field| field.key == "name" && field.value == "Acme")
        );
        assert!(
            entry
                .preview_lines
                .iter()
                .any(|line| line == "  city : Bratislava")
        );
        assert!(!entry.fields.iter().any(|field| field.key == "1"));
    }

    #[test]
    fn target_id_results_keep_all_display_values_on_one_line() {
        let hit = Hit {
            id: 1,
            score: 1.0,
            content_json: r#"{"id":1,"short_name":"aa","long_name":"Long name"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["aa".to_string(), "Long name".to_string()],
            row_display_columns: vec!["short_name".to_string(), "long_name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::ProfileWide,
            Some("customer_id"),
            true,
            &[],
            &columns_by_table(),
            &hit,
            false,
        );

        assert_eq!(entry.label, "aa Long name:1");
    }

    #[test]
    fn target_mode_text_results_use_the_configured_display_label() {
        let hit = Hit {
            id: 3,
            score: 1.0,
            content_json: r#"{"id":3,"name":"a"}"#.to_string(),
            table_name: "table_1".to_string(),
            row_display_values: vec!["a".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "table_2",
            FormPickerSearchScope::CurrentTable,
            Some("table_1_id"),
            false,
            &[],
            &HashMap::new(),
            &hit,
            false,
        );

        assert_eq!(entry.label, "a:3");
    }

    #[test]
    fn target_picker_entries_are_selectable_reference_options() {
        let entries = build_target_picker_entries(&query_context());
        let picker = PickerData::with_entries(entries);

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("customer_id -> customer")
        );
        assert_eq!(
            selected_target_option(&picker).as_deref(),
            Some("customer_id")
        );
    }

    #[test]
    fn target_column_picker_entries_are_selectable_column_options() {
        let entries = build_target_column_picker_entries(
            Some("customer_id"),
            &["id".to_string(), "name".to_string()],
        );
        let picker = PickerData::with_entries(entries);

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("id")
        );
        assert_eq!(
            selected_target_column_option(&picker),
            Some(("customer_id".to_string(), "id".to_string()))
        );
    }

    #[test]
    fn target_row_selection_requires_target_query() {
        let hit = Hit {
            id: 3,
            score: 1.0,
            content_json: r#"{"id":3,"1":"Acme"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::CurrentTable,
            Some("customer_id"),
            false,
            &[],
            &columns_by_table(),
            &hit,
            false,
        );
        let mut picker = PickerData::with_entries(vec![entry]);

        assert_eq!(selected_target_row(&picker), None);

        picker
            .input_mut()
            .set_text("%target customer_id acme".to_string());

        assert_eq!(
            selected_target_row(&picker),
            Some((
                "customer_id".to_string(),
                3,
                "Acme:3".to_string(),
                vec!["Acme".to_string()],
            ))
        );
    }

    #[test]
    fn exact_target_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker
            .input_mut()
            .set_text("%target customer_id customer:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn exact_target_column_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
            PickerField::new("column", "city"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker
            .input_mut()
            .set_text("%target customer_id %column city customer:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn dynamic_scope_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
            PickerField::new("name", "acme"),
            PickerField::new("city", "bratislava"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(
            FormPickerSearchScope::CurrentTable,
            &["city".to_string()],
        ));
        picker
            .input_mut()
            .set_text("%target customer_id %city bratislava customer:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn multiple_dynamic_scopes_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
            PickerField::new("name", "acme"),
            PickerField::new("city", "bratislava"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(
            FormPickerSearchScope::CurrentTable,
            &["name".to_string(), "city".to_string()],
        ));
        picker
            .input_mut()
            .set_text("%target customer_id %name acme %city bratislava customer:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn partial_row_option_query_keeps_existing_selection_options() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("%target customer_id customer");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn exact_raw_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("apple:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "invoice"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("apple:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn colon_row_id_query_does_not_keep_existing_selection_option() {
        let entry = PickerEntry::new(":3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "invoice"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text(":3");
        picker.refresh_filter();

        assert!(!query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn partial_raw_row_option_query_keeps_existing_selection_options() {
        let entry = PickerEntry::new("apple:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "invoice"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("app");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn non_prefix_row_option_query_still_allows_search() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("%target customer_id acme");
        picker.refresh_filter();

        assert!(!query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn long_row_option_query_matches_bounded_completion_text() {
        let entry =
            PickerEntry::new("abcdefghijklmnopqrstuvwxyz1234567890:3", vec![]).with_fields(vec![
                PickerField::new("record_id", "3"),
                PickerField::new("table", "invoice"),
                PickerField::new("completion", "abcdefghijklmnopqrstuvwxyz1..."),
            ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker
            .input_mut()
            .set_text("abcdefghijklmnopqrstuvwxyz1...");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }
}
