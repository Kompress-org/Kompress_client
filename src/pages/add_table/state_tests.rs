mod tests {
    use crate::executor::handler::tests::PageOutcomeExt as _;
    use super::*;
    use crate::executor::action::AppAction;
    use common::proto::kompress::table_definition::{
        ColumnTypeSpelling, list_column_types_response::ColumnType,
    };
    use tui_pages::canvas::DataProvider;

    fn state_with_server_column_types() -> AddTableState {
        let mut state = AddTableState::default();
        state.available_column_types = [
            "text",
            "boolean",
            "date",
            "time",
            "instant",
            "raw_datetime",
            "phone",
            "iban",
            "email_address",
            "credit_card",
            "gtin_8",
            "gtin_12",
            "gtin_13",
            "gtin_14",
            "money",
            "account",
            "accounting",
            "int",
            "bigint",
        ]
        .into_iter()
        .map(|name| ColumnType {
            name: name.to_string(),
            sql_type: String::new(),
            declarable: true,
            compound: name == "accounting",
            spelling: ColumnTypeSpelling::Bare.into(),
            requires_currency: matches!(name, "money" | "accounting"),
            creation_only: matches!(name, "account" | "accounting"),
            allows_quantity_ledger: matches!(name, "money" | "numeric" | "int" | "bigint"),
            allows_boolean_ledger: name == "boolean",
            allows_unique: false,
            group: String::new(),
            generated_columns: Vec::new(),
        })
        .map(|entry| super::super::data::ColumnType::try_from(entry).unwrap())
        .collect();
        state
    }

    #[test]
    fn builtin_global_profile_selects_global_table_creation() {
        let page = AddTablePageState::new("global".to_string());
        assert!(page.state().is_global());
        assert!(!page.state().creating_new_profile);
        assert!(validate_identifier("global", "Profile name", false).is_some());
        assert!(validate_identifier("global", "Table name", true).is_none());
    }

    #[test]
    fn new_without_profile_requests_new_profile_name() {
        let page = AddTablePageState::new(String::new());

        assert!(page.state().creating_new_profile);
        assert_eq!(page.state().input_field_count(), 10);
        assert_eq!(page.state().field_name(0), "Scope");
        assert_eq!(page.state().field_name(1), "Profile name");
        assert_eq!(page.state().field_name(2), "Accounting currency");
        assert_eq!(page.state().field_value(2), "");
        assert_eq!(page.state().field_name(12), "Rate source");
        assert_eq!(page.state().field_name(13), "Initial foreign currencies");
        assert_eq!(page.state().field_name(3), "Table name");
        assert_eq!(page.state().field_name(4), "Column name");
        assert!(page.state().supports_suggestions(0));
        assert!(page.state().supports_suggestions(1));
        assert!(page.state().supports_suggestions(2));
        assert!(page.state().supports_suggestions(5));
        assert!(page.state().supports_suggestions(10));
        assert!(page.state().supports_suggestions(11));
    }

    #[test]
    fn existing_profile_hides_accounting_currency() {
        let page = AddTablePageState::new("billing".to_string());

        assert_eq!(
            page.state()
                .field_visibility(1, tui_pages::canvas::FieldVisibilityContext::new(None)),
            tui_pages::canvas::FieldVisibility::Hidden
        );
    }

    #[test]
    fn conversion_targets_the_accounting_currency_of_the_profile_it_is_in() {
        let mut state = AddTableState {
            creating_new_profile: false,
            profile_accounting_currency: "EUR".to_string(),
            accounting_currency: "czk".to_string(),
            ..AddTableState::default()
        };
        assert_eq!(state.conversion_target(), "EUR");
        state.creating_new_profile = true;
        assert_eq!(state.conversion_target(), "CZK");
        state.conversion_target_input = "usd".to_string();
        assert_eq!(state.conversion_target(), "USD");
    }

    #[test]
    fn new_profile_accounting_currency_must_exist_in_iso_registry() {
        let mut state = AddTableState {
            creating_new_profile: true,
            accounting_currency: "AAA".to_string(),
            ..AddTableState::default()
        };

        assert!(validate_accounting_currency(&state).is_some());

        state.accounting_currency = "eur".to_string();

        assert_eq!(validate_accounting_currency(&state), None);

        state.accounting_currency = " EUR".to_string();

        assert!(validate_accounting_currency(&state).is_some());
    }

    #[test]
    fn field_type_validation_accepts_only_server_canonical_add_table_types() {
        let state = state_with_server_column_types();
        for field_type in [
            "date",
            "time",
            "instant",
            "raw_datetime",
            "phone",
            "iban",
            "email_address",
            "credit_card",
            "gtin_8",
            "gtin_12",
            "gtin_13",
            "gtin_14",
            "account",
            "accounting",
        ] {
            assert_eq!(validate_field_type(&state, field_type), None);
        }

        assert!(validate_field_type(&state, "temporal").is_some());
        assert!(validate_field_type(&state, "gtin").is_some());
        assert!(validate_field_type(&state, "timestamptz").is_some());
        assert!(validate_field_type(&state, "numeric").is_some());
    }

    #[test]
    fn save_requires_profile_name_when_creating_new_profile() {
        let mut page = AddTablePageState::new(String::new());
        page.state_mut().table_name = "invoice".to_string();
        page.state_mut()
            .columns
            .push(crate::pages::add_table::data::ColumnDefinition {
                link_mode: common::proto::kompress::table_definition::LinkMode::Lookup,
                quantity_ledger: false,
                name: "total".to_string(),
                data_type: "int".to_string(),
                indexed: false,
                money_mode: crate::pages::add_table::data::MoneyMode::Exact,
                currency: String::new(),
                selected: false,
                required: false,
                overridable: false,
                conversion: None,
                exchange_rate: None,
                ledger_postings: Vec::new(),
            });

        let result = page.try_save().unwrap();

        match result {
            Some(AppAction::ShowDialog { title, message, .. }) => {
                // These now resolve through i18n (default English locale).
                assert_eq!(title, crate::tr!("dialog-save-error-title"));
                assert_eq!(message, crate::tr!("error-profile-name-empty"));
            }
            other => panic!("expected profile-name save error, got {:?}", other),
        }
    }

    #[test]
    fn save_uses_entered_profile_name_when_creating_new_profile() {
        let mut page = AddTablePageState::new(String::new());
        page.state_mut().available_column_types = state_with_server_column_types().available_column_types;
        page.state_mut().profile_name_input = "billing".to_string();
        page.state_mut().accounting_currency = "EUR".to_string();
        page.state_mut().table_name = "invoice".to_string();
        page.state_mut()
            .columns
            .push(crate::pages::add_table::data::ColumnDefinition {
                link_mode: common::proto::kompress::table_definition::LinkMode::Lookup,
                quantity_ledger: false,
                name: "total".to_string(),
                data_type: "int".to_string(),
                indexed: false,
                money_mode: crate::pages::add_table::data::MoneyMode::Exact,
                currency: String::new(),
                selected: false,
                required: false,
                overridable: false,
                conversion: None,
                exchange_rate: None,
                ledger_postings: Vec::new(),
            });

        let result = page.try_save().unwrap();

        match result {
            Some(AppAction::TriggerSaveTable { draft }) => {
                assert!(draft.creating_new_profile);
                assert_eq!(draft.profile_name, "billing");
                assert_eq!(draft.accounting_currency, "EUR");
            }
            other => panic!("expected save-table action, got {:?}", other),
        }
    }

    #[test]
    fn continue_blocks_duplicate_table_name() {
        let mut page = AddTablePageState::new("billing".to_string());
        page.state_mut().table_name = "invoice".to_string();
        page.state_mut().existing_profile_tables = vec!["invoice".to_string()];
        page.state_mut()
            .columns
            .push(crate::pages::add_table::data::ColumnDefinition {
                link_mode: common::proto::kompress::table_definition::LinkMode::Lookup,
                quantity_ledger: false,
                name: "total".to_string(),
                data_type: "int".to_string(),
                indexed: false,
                money_mode: crate::pages::add_table::data::MoneyMode::Exact,
                currency: String::new(),
                selected: false,
                required: false,
                overridable: false,
                conversion: None,
                exchange_rate: None,
                ledger_postings: Vec::new(),
            });

        let result = page.continue_to_options().unwrap();

        // Continue is refused: the page stays on the Columns step ...
        assert_eq!(page.state().step, AddTableStep::Columns);
        // ... and only an informational dialog is produced.
        assert!(matches!(
            result.app_action(),
            Some(AppAction::ShowDialog { .. })
        ));
    }
    #[test]
    fn conversion_draft_preview_focus_skips_generated_rows() {
        use crate::pages::add_table::data::{ColumnDefinition, MoneyMode};
        let mut page = AddTablePageState::new("books".into());
        for (name, conversion) in [("price", true), ("date", false)] {
            page.state_mut().columns.push(ColumnDefinition {
                link_mode: common::proto::kompress::table_definition::LinkMode::Lookup,
                name: name.into(),
                data_type: if conversion { "money" } else { "date" }.into(),
                indexed: false,
                quantity_ledger: false,
                money_mode: MoneyMode::Exact,
                currency: "EUR".into(),
                selected: false,
                required: !conversion,
                overridable: false,
                conversion: conversion.then(|| common::proto::kompress::table_definition::ConversionDefinition {
                    column: "Converted price".into(),
                    rate_column: "Invoice".into(),
                    ledger_postings: Vec::new(),
                }),
                exchange_rate: None,
                ledger_postings: Vec::new(),
            });
        }
        assert_eq!(page.state().preview_column_row(0), 2);
        assert_eq!(page.state().preview_column_row(1), 5);
        assert_eq!(page.column_count(), 2);
        assert_eq!(page.row_display_candidate_count(), 3);
    }

}
