mod tests {
    use super::*;

    fn column_type(name: &str, group: &str) -> ProtoColumnType {
        ProtoColumnType {
            name: name.to_string(),
            sql_type: String::new(),
            declarable: true,
            compound: name == "accounting",
            spelling: ColumnTypeSpelling::Bare.into(),
            requires_currency: matches!(name, "money" | "accounting"),
            creation_only: matches!(name, "account" | "accounting"),
            allows_quantity_ledger: matches!(name, "int" | "bigint" | "numeric" | "money"),
            allows_boolean_ledger: name == "boolean",
            allows_unique: false,
            group: group.to_string(),
            generated_columns: Vec::new(),
        }
    }

    fn server_column_types() -> Vec<ColumnType> {
        vec![
            column_type("account", ""),
            column_type("accounting", ""),
            column_type("bigint", ""),
            column_type("date", "temporal"),
            column_type("duration", ""),
            column_type("gtin_8", "gtin"),
            column_type("gtin_12", "gtin"),
            column_type("gtin_13", "gtin"),
            column_type("gtin_14", "gtin"),
            column_type("instant", "temporal"),
            column_type("numeric", ""),
            column_type("raw_datetime", "temporal"),
            column_type("text", ""),
            column_type("time", "temporal"),
            ProtoColumnType {
                name: "phone_extension".to_string(),
                declarable: false,
                ..column_type("phone_extension", "")
            },
        ]
        .into_iter()
        .map(|entry| ColumnType::try_from(entry).unwrap())
        .collect()
    }

    fn enum_ledger_column_type() -> ColumnType {
        ColumnType::try_from(ProtoColumnType {
            spelling: ColumnTypeSpelling::Options.into(),
            ..column_type("enum_ledger", "")
        }).unwrap()
    }

    #[test]
    fn enum_ledger_support_requires_a_declarable_options_entry() {
        let mut state = AddTableState::default();
        state.available_column_types = server_column_types();
        assert!(!state.supports_column_type("enum_ledger(a, b)"));

        state.available_column_types.push(enum_ledger_column_type());
        assert!(state.supports_column_type("enum_ledger(a, b)"));
        assert!(!state.supports_column_type("enum_ledger(a)"));
        assert!(state.available_column_types.last().unwrap().field_type.is_none());

        state.available_column_types.last_mut().unwrap().metadata.declarable = false;
        assert!(!state.supports_column_type("enum_ledger(a, b)"));
    }

    #[test]
    fn enum_ledger_suggestion_can_be_completed_and_stores_canonical_type() {
        let mut state = AddTableState::default();
        state.available_column_types = server_column_types();
        assert!(column_type_suggestions_sync("enum", &state.available_column_types).is_empty());
        state.available_column_types.push(enum_ledger_column_type());
        let suggestions = column_type_suggestions_sync("enum", &state.available_column_types);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].display_text, "enum_ledger");
        assert_eq!(suggestions[0].value_to_store, "enum_ledger(");

        state.set_field_value(5, suggestions[0].value_to_store.clone());
        state.set_field_value(5, format!("{} Expected , Received)", state.column_type_input));
        state.column_name_input = "status".to_string();
        assert_eq!(state.canonical_column_type_input().as_deref(), Some("enum_ledger(Expected, Received)"));
        state.column_quantity_ledger_input = "yes".to_string();
        state.add_column_from_inputs();
        assert!(state.columns.is_empty());

        state.column_quantity_ledger_input = "no".to_string();
        state.add_column_from_inputs();
        assert_eq!(state.columns[0].data_type, "enum_ledger(Expected, Received)");
        assert!(!state.columns[0].quantity_ledger);
    }

    #[test]
    fn profile_suggestions_require_more_than_two_chars() {
        let profiles = vec!["billing".to_string(), "bookkeeping".to_string()];
        assert!(profile_name_suggestions("bi", &profiles).is_empty());

        let hits = profile_name_suggestions("bil", &profiles);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].value_to_store, "billing");
    }

    #[test]
    fn money_column_input_adds_rounding_field() {
        let mut state = AddTableState::default();
        assert_eq!(state.field_count(), 29);
        assert_eq!(state.input_field_count(), 6);
        assert_eq!(state.field_name(10), "Indexing");
        assert_eq!(state.field_value(10), "no");
        assert_eq!(state.field_name(11), "Quantity ledger");
        assert_eq!(state.field_value(11), "no");
        assert_eq!(
            state.field_visibility(8, FieldVisibilityContext::new(None)),
            FieldVisibility::Hidden
        );

        state.column_type_input = "money".to_string();

        assert_eq!(state.field_count(), 29);
        assert_eq!(state.input_field_count(), 9);
        assert_eq!(state.field_name(8), "Rounding");
        assert_eq!(state.field_value(8), "none");
        assert_eq!(state.field_name(9), "Currency");
        assert_eq!(state.field_value(9), "");
        assert_eq!(state.field_name(10), "Indexing");
        assert_eq!(state.field_name(11), "Quantity ledger");
    }

    #[test]
    fn temporal_input_adds_subtype_field_and_stores_canonical_type() {
        let mut state = AddTableState::default();
        state.available_column_types = server_column_types();
        state.column_name_input = "occurred_at".to_string();
        state.set_field_value(5, "temporal".to_string());

        assert_eq!(state.input_field_count(), 7);
        assert_eq!(state.field_name(6), "Temporal type");
        assert_eq!(
            state.field_visibility(6, FieldVisibilityContext::new(None)),
            FieldVisibility::Visible
        );

        for temporal_type in ["date", "time", "instant", "raw_datetime"] {
            state.set_field_value(6, temporal_type.to_string());
            assert_eq!(
                state.canonical_column_type_input().as_deref(),
                Some(temporal_type)
            );
        }

        state.add_column_from_inputs();

        assert_eq!(state.columns[0].data_type, "raw_datetime");
        assert!(state.temporal_type_input.is_empty());
    }

    #[test]
    fn gtin_input_adds_subtype_field_and_stores_canonical_type() {
        let mut state = AddTableState::default();
        state.available_column_types = server_column_types();
        state.column_name_input = "barcode".to_string();
        state.set_field_value(5, "gtin".to_string());

        assert_eq!(state.input_field_count(), 7);
        assert_eq!(state.field_name(7), "GTIN type");

        for (gtin_type, canonical_type) in [
            ("8", "gtin_8"),
            ("12", "gtin_12"),
            ("13", "gtin_13"),
            ("14", "gtin_14"),
        ] {
            state.set_field_value(7, gtin_type.to_string());
            assert_eq!(
                state.canonical_column_type_input().as_deref(),
                Some(canonical_type)
            );
        }

        state.add_column_from_inputs();

        assert_eq!(state.columns[0].data_type, "gtin_14");
        assert!(state.gtin_type_input.is_empty());
    }

    #[test]
    fn column_type_suggestions_only_offer_supported_ui_categories() {
        let available = server_column_types();
        let values = column_type_suggestions_sync("", &available)
            .into_iter()
            .map(|suggestion| suggestion.value_to_store)
            .collect::<Vec<_>>();

        assert!(values.contains(&"temporal".to_string()));
        assert!(values.contains(&"gtin".to_string()));
        assert!(!values.contains(&"timestamptz".to_string()));
        assert!(!values.iter().any(|value| value.starts_with("decimal")));
        assert!(!values.contains(&"phone_extension".to_string()));
        assert_eq!(
            values,
            [
                "text",
                "account",
                "accounting",
                "temporal",
                "gtin",
                "bigint",
                "duration",
                "numeric",
            ]
        );

        for suggestion in column_type_suggestions_sync("", &available) {
            assert_eq!(suggestion.display_text, suggestion.value_to_store);
        }
    }

    #[test]
    fn money_inputs_set_new_column_behavior() {
        let mut state = AddTableState::default();
        state.column_name_input = "amount".to_string();
        state.column_type_input = "money".to_string();
        state.column_rounding_input = "half-up".to_string();
        state.column_currency_input = "EUR".to_string();

        state.add_column_from_inputs();

        assert_eq!(state.columns[0].money_mode, MoneyMode::Rounded);
        assert_eq!(state.columns[0].currency, "EUR");
        assert_eq!(state.column_rounding_input, "none");
        assert_eq!(state.column_currency_input, "");
    }

    #[test]
    fn accounting_needs_no_manual_relation_configuration() {
        let mut state = AddTableState::default();
        state.available_column_types = server_column_types();
        state.column_type_input = "accounting".to_string();
        state.column_currency_input = "EUR".to_string();

        state.add_column_from_inputs();

        assert!(state.has_accounting());
        assert!(state.relation_tables.is_empty());
    }

    #[test]
    fn indexing_input_marks_new_column_as_indexed() {
        let mut state = AddTableState::default();
        state.column_name_input = "reference".to_string();
        state.column_type_input = "text".to_string();
        state.column_indexing_input = "yes".to_string();

        state.add_column_from_inputs();

        assert!(state.columns[0].indexed);
        assert_eq!(state.column_indexing_input, "no");
    }

    #[test]
    fn quantity_ledger_input_marks_new_column() {
        let mut state = AddTableState::default();
        state.column_name_input = "stock".to_string();
        state.column_type_input = "int".to_string();
        state.column_quantity_ledger_input = "yes".to_string();

        state.add_column_from_inputs();

        assert!(state.columns[0].quantity_ledger);
        assert_eq!(state.column_quantity_ledger_input, "no");
    }

    fn state_with_columns(names: &[&str]) -> AddTableState {
        let mut state = AddTableState::default();
        for name in names {
            state.column_name_input = (*name).to_string();
            state.column_type_input = "text".to_string();
            state.add_column_from_inputs();
        }
        state
    }

    #[test]
    fn row_display_columns_default_to_none_and_select_a_user_column() {
        let mut state = state_with_columns(&["name"]);

        assert!(state.row_display_columns.is_empty());
        assert_eq!(state.row_display_candidate_count(), 2);

        state.toggle_row_display_candidate(1);

        assert_eq!(state.row_display_columns, ["name"]);
    }

    #[test]
    fn selecting_a_second_display_column_keeps_both_in_selection_order() {
        let mut state = state_with_columns(&["name", "ico"]);

        // Two rows named "Acme" are only told apart by a second column.
        state.toggle_row_display_candidate(1);
        state.toggle_row_display_candidate(2);

        assert_eq!(state.row_display_columns, ["name", "ico"]);
        assert_eq!(state.row_display_position("name"), Some(1));
        assert_eq!(state.row_display_position("ico"), Some(2));
    }

    #[test]
    fn toggling_a_chosen_display_column_removes_it_and_renumbers_the_rest() {
        let mut state = state_with_columns(&["name", "ico"]);
        state.toggle_row_display_candidate(1);
        state.toggle_row_display_candidate(2);

        state.toggle_row_display_candidate(1);

        assert_eq!(state.row_display_columns, ["ico"]);
        assert_eq!(state.row_display_position("ico"), Some(1));
    }

    #[test]
    fn choosing_id_clears_the_display_columns() {
        let mut state = state_with_columns(&["name", "ico"]);
        state.toggle_row_display_candidate(1);
        state.toggle_row_display_candidate(2);

        state.toggle_row_display_candidate(0);

        assert!(state.row_display_columns.is_empty());
    }

    #[test]
    fn deleting_a_display_column_drops_it_and_leaves_the_others() {
        let mut state = state_with_columns(&["name", "ico"]);
        state.toggle_row_display_candidate(1);
        state.toggle_row_display_candidate(2);
        state.toggle_column_selected(0);

        state.delete_selected_columns().unwrap();

        assert_eq!(state.row_display_columns, ["ico"]);
    }

    #[test]
    fn deleting_every_display_column_leaves_rows_identified_by_id() {
        let mut state = state_with_columns(&["name"]);
        state.toggle_row_display_candidate(1);
        state.toggle_column_selected(0);

        state.delete_selected_columns().unwrap();

        assert!(state.row_display_columns.is_empty());
    }

    #[test]
    fn currency_suggestions_prioritize_eur_czk_and_usd() {
        let suggestions = currency_suggestions("");
        let codes = suggestions
            .iter()
            .take(3)
            .map(|suggestion| suggestion.value_to_store.as_str())
            .collect::<Vec<_>>();

        assert_eq!(codes, vec!["EUR", "CZK", "USD"]);
        assert!(suggestions.iter().any(|suggestion| {
            suggestion.value_to_store == "GBP" && suggestion.display_text.contains("Pound")
        }));
    }

    #[test]
    fn linked_projection_type_names_a_draft_link_and_source_column() {
        assert_eq!(
            parse_projection_type("from(customer.name)"),
            Some(("customer".to_string(), "name".to_string()))
        );
        assert_eq!(parse_projection_type("from(customer)"), None);

        let mut state = AddTableState::default();
        state.relation_tables.push("customers".to_string());
        assert!(state.supports_column_type("link(customers)"));
        state.columns.push(ColumnDefinition {
            link_mode: common::proto::kompress::table_definition::LinkMode::Lookup,
            name: "customer".to_string(),
            data_type: "link(customers)".to_string(),
            indexed: false,
            quantity_ledger: false,
            money_mode: MoneyMode::Exact,
            currency: String::new(),
            selected: false,
            required: false,
            overridable: false,
            conversion: None,
            exchange_rate: None,
            ledger_postings: Vec::new(),
        });
        assert!(state.supports_column_type("from(customer.name)"));
        assert!(!state.supports_column_type("from(supplier.name)"));
    }

    #[test]
    fn server_column_types_reject_unknown_types() {
        assert!(ColumnType::try_from(column_type("unknown_type", "")).is_err());
    }

    #[test]
    fn link_input_preserves_the_target_table_name() {
        let mut state = AddTableState::default();
        state.relation_tables = vec!["Customers".to_string()];
        state.column_name_input = "customer".to_string();
        state.column_type_input = "LINK(Customers)".to_string();
        assert!(state.supports_column_type(&state.column_type_input));
        assert_eq!(
            state.add_column_from_inputs(),
            Some(crate::tr!("status-column-added", "column" => "customer"))
        );
        assert_eq!(state.columns[0].data_type, "link(Customers)");
    }

    #[test]
    fn link_mode_choice_is_visible_only_for_links_and_resets_after_creation() {
        let mut state = AddTableState::default();
        let field = AddTableState::LINK_MODE_FIELD_INDEX;
        assert_eq!(state.field_visibility(field, FieldVisibilityContext::new(None)), FieldVisibility::Hidden);
        state.column_type_input = "link(customers)".into();
        state.column_name_input = "customer".into();
        assert_eq!(state.field_visibility(field, FieldVisibilityContext::new(None)), FieldVisibility::Visible);
        assert_eq!(state.field_value(field), "LOOKUP");
        assert!(matches!(state.suggestion_trigger(field), SuggestionTrigger::WhenFieldStarts));
        let suggestions = state.fetch_suggestions_sync(field, "cop");
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value_to_store, "COPIED");
        state.set_field_value(field, "COPIED".into());
        state.add_column_from_inputs();
        assert_eq!(state.columns[0].link_mode, LinkMode::Copied);
        assert_eq!(state.field_value(field), "LOOKUP");
        state.column_type_input = "link(customers)".into();
        state.column_name_input = "other".into();
        state.add_column_from_inputs();
        assert_eq!(state.columns[1].link_mode, LinkMode::Lookup);
    }

    #[test]
    fn invalid_link_mode_is_rejected_and_non_links_always_use_lookup() {
        let mut state = AddTableState::default();
        state.column_type_input = "link(customers)".into();
        state.column_name_input = "customer".into();
        state.column_link_mode_input = "unknown".into();
        state.add_column_from_inputs();
        assert!(state.columns.is_empty());
        state.column_type_input = "text".into();
        state.column_link_mode_input = "COPIED".into();
        state.add_column_from_inputs();
        assert_eq!(state.columns[0].link_mode, LinkMode::Lookup);
    }

    #[test]
    fn invalid_type_input_reports_an_error_without_adding_a_column() {
        let mut state = AddTableState::default();
        state.column_name_input = "amount".to_string();
        state.column_type_input = "money(2)".to_string();
        assert!(state.add_column_from_inputs().is_some());
        assert!(state.columns.is_empty());
    }

    #[test]
    fn named_rate_suggests_existing_settings_and_checks_the_pair() {
        let mut state = AddTableState::default();
        state.column_name_input = "Date".into();
        state.column_type_input = "date".into();
        state.column_required_input = "yes".into();
        state.add_column_from_inputs();
        for column in ["Net", "VAT"] {
            state.column_name_input = column.into();
            state.column_type_input = "money".into();
            state.column_currency_input = "USD".into();
            state.column_convert_input = "yes".into();
            if column == "Net" {
                state.conversion_target_input = "EUR".into();
                state.conversion_date_input = "Date".into();
            } else {
                let groups = state.fetch_suggestions_sync(AddTableState::RATE_COLUMN_FIELD_INDEX, "Inv");
                assert_eq!(groups[0].value_to_store, "Invoice");
            }
            state.set_field_value(AddTableState::RATE_COLUMN_FIELD_INDEX, "Invoice".into());
            if column == "VAT" {
                state.column_currency_input = "CZK".into();
                assert!(state.add_column_from_inputs().is_some());
                assert_eq!(state.columns.len(), 3);
                state.column_currency_input = "USD".into();
            }
            state.add_column_from_inputs();
            let conversion = state.columns.last().unwrap().conversion.as_ref().unwrap();
            assert_eq!(conversion.rate_column, "Invoice");
            let rate = state.rate(&conversion.rate_column).unwrap();
            assert_eq!(rate.target_currency, "EUR");
            assert_eq!(rate.date_column, "Date");
            assert!(state.rate_column_input.is_empty());
        }
        state.columns[2].selected = true;
        state.delete_selected_columns().unwrap();
        assert_eq!(state.columns[2].name, "VAT");
        assert!(state.rate("Invoice").is_some());
        state.columns[1].selected = true;
        assert!(state.delete_selected_columns().is_err());
    }

    #[test]
    fn standalone_header_rate_does_not_require_a_money_column() {
        let mut state = AddTableState::default();
        state.column_name_input = "issued".into();
        state.column_type_input = "date".into();
        state.column_required_input = "yes".into();
        state.add_column_from_inputs();
        state.available_column_types.push(ColumnType::try_from(column_type("exchange_rate", "")).unwrap());
        let types = state.fetch_suggestions_sync(AddTableState::COLUMN_TYPE_FIELD_INDEX, "rate");
        let kind = types.into_iter().find(|item| item.value_to_store == "exchange_rate").unwrap();
        assert!(!state.supports_column_type("link(rate_evidence)"));
        assert!(state.supports_column_type(&kind.value_to_store));
        state.column_name_input = "invoice".into();
        state.column_type_input = kind.value_to_store;
        state.column_currency_input = "CZK".into();
        state.conversion_target_input = "EUR".into();
        state.conversion_date_input = "issued".into();
        state.add_column_from_inputs();
        assert_eq!(state.columns[1].data_type, "exchange_rate");
        assert_eq!(state.columns[1].link_mode, LinkMode::Lookup);
        assert!(state.columns[1].conversion.is_none());
        assert_eq!(state.rate("invoice").unwrap().source_currency, "CZK");
    }

    #[test]
    fn inherited_rate_needs_no_line_date_and_posts_the_converted_amount() {
        let mut state = AddTableState::default();
        state.column_name_input = "Invoice".into();
        state.column_type_input = "link(Invoices)".into();
        state.add_column_from_inputs();
        state.column_name_input = "Invoice rate".into();
        state.column_type_input = "exchange_rate".into();
        state.owner_link_input = "Invoice".into();
        state.owner_rate_input = "Quote".into();
        state.column_currency_input = "USD".into();
        state.conversion_target_input = "EUR".into();
        assert_eq!(state.field_visibility(AddTableState::CONVERSION_DATE_FIELD_INDEX,
            FieldVisibilityContext::new(None)), FieldVisibility::Hidden);
        state.add_column_from_inputs();
        let rate = state.rate("Invoice rate").unwrap();
        assert_eq!(rate.owner_rate_column, "Quote");
        assert!(rate.date_column.is_empty());
        state.column_name_input = "Net".into();
        state.column_type_input = "money".into();
        state.column_currency_input = "USD".into();
        state.set_field_value(AddTableState::CONVERT_FIELD_INDEX, "yes".into());
        state.set_field_value(AddTableState::RATE_COLUMN_FIELD_INDEX, "Invoice rate".into());
        state.converted_posting_link = "Invoice".into();
        state.converted_posting_target = "Balance EUR".into();
        state.add_column_from_inputs();
        let net = &state.columns[2];
        assert!(net.ledger_postings.is_empty());
        let conversion = net.conversion.as_ref().unwrap();
        assert_eq!(conversion.rate_column, "Invoice rate");
        assert_eq!(conversion.ledger_postings[0].target_column, "Balance EUR");
        state.columns[0].selected = true;
        assert!(state.delete_selected_columns().is_err());
    }

    #[test]
    fn conversion_draft_requires_required_date_and_preserves_contract() {
        let mut state = AddTableState::default();
        state.column_type_input = "money".into();
        state.set_field_value(AddTableState::CONVERT_FIELD_INDEX, "yes".into());
        assert_eq!(state.column_convert_input, "no");
        assert_eq!(state.fetch_suggestions_sync(AddTableState::CONVERT_FIELD_INDEX, "").len(), 1);
        for (name, kind, required) in [("optional_date", "date", false), ("timestamp", "instant", true), ("invoice_date", "date", true)] {
            state.column_name_input = name.into();
            state.column_type_input = kind.into();
            state.column_required_input = if required { "yes" } else { "no" }.into();
            state.add_column_from_inputs();
        }
        let dates = state.fetch_suggestions_sync(AddTableState::CONVERSION_DATE_FIELD_INDEX, "");
        assert_eq!(dates.len(), 1);
        assert_eq!(dates[0].value_to_store, "invoice_date");
        state.column_name_input = "price".into();
        state.column_type_input = "money".into();
        state.column_currency_input = "USD".into();
        state.profile_accounting_currency = "EUR".into();
        state.set_field_value(AddTableState::CONVERT_FIELD_INDEX, "yes".into());
        assert_eq!(state.field_value(AddTableState::CONVERSION_TARGET_FIELD_INDEX), "EUR");
        state.set_field_value(AddTableState::CONVERSION_TARGET_FIELD_INDEX, "czk".into());
        assert_eq!(state.profile_accounting_currency, "EUR");
        state.conversion_date_input = "optional_date".into();
        state.add_column_from_inputs();
        assert_eq!(state.columns.len(), 3);
        state.conversion_date_input = "invoice_date".into();
        state.add_column_from_inputs();
        let conversion = state.columns[4].conversion.as_ref().unwrap();
        assert_eq!(conversion.column, "");
        assert_eq!(conversion.rate_column, "price_rate");
        let rate = state.rate(&conversion.rate_column).unwrap();
        assert_eq!(rate.target_currency, "CZK");
        assert_eq!(rate.date_column, "invoice_date");
        assert_eq!(state.conversion_target_input, "");
        assert_eq!(state.column_convert_input, "no");
        assert_eq!(state.preview_column_row(5), 9);
        state.columns[2].selected = true;
        assert!(state.delete_selected_columns().is_err());
        assert_eq!(state.columns.len(), 5);
    }

}
