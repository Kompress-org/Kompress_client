mod tests {
    use super::{
        ClientFieldSemantic, FieldDefinition, FormFilter, FormState,
        LinkMode, LoadedFormRecord, ReferenceDisplayFields,
    };
    use crate::services::grpc_client::PostOperation;
    use common::carry::{CarryDestination, CarryRule, CarryRuleKind, CarryTransfer};
    use common::domain::RecordRevision;
    use common::proto::kompress::search::{ColumnConstraint, MatchMode, search_response::Hit};
    use std::collections::{BTreeMap, HashMap, HashSet};
    use tui_pages::canvas::{
        AppMode, DataProvider, FieldSemantic, FieldVisibility, FieldVisibilityContext,
        JiffDateOrder, JiffFieldType, PhoneNumberCountry, SuggestionItem, SuggestionQuery,
    };
    #[cfg(feature = "validation")]
    use tui_pages::canvas::{DisplayMask, MaskStorageMode, ValidationConfigBuilder};

    #[test]
    fn source_currency_is_loaded_and_used_for_money_without_being_written() {
        use common::proto::kompress::common::{CellKind, CurrencyFill, cell_value::Kind};
        use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
        let columns = vec![
            TableColumn {
                name: "Debit".into(), field_type: "money".into(), cell_kind: CellKind::Money as i32,
                currency_column: "Mena".into(), currency_fill: CurrencyFill::LockedToSource as i32,
                currency_source_link: "Account".into(), ..Default::default()
            },
            TableColumn {
                name: "Credit".into(), field_type: "money".into(), cell_kind: CellKind::Money as i32,
                currency_column: "Mena".into(), currency_fill: CurrencyFill::LockedToSource as i32,
                currency_source_link: "Account".into(), ..Default::default()
            },
            TableColumn {
                name: "Account".into(), field_type: "text".into(), cell_kind: CellKind::Text as i32,
                ..Default::default()
            },
        ];
        let groups = common::money_layout::money_groups(&columns);
        let mut fields = columns.iter().map(|column| FieldDefinition {
            original_display_name: column.name.clone(), display_name: column.name.clone(),
            data_key: column.name.clone(), field_type: common::field_type::FieldType::parse(&column.field_type).unwrap(),
            is_link: false, is_computed: false, link_target_table: None,
        }).collect();
        let (indices, fixed) = FormState::lay_out_money_fields(&mut fields, &groups);
        assert_eq!(indices, [2, 3, 0]);
        let mut form = FormState::new("books".into(), "journal".into(), fields);
        form.money_groups = groups;
        form.fixed_currencies = fixed;
        form.set_read_only_fields(vec![1]);
        assert_eq!(form.fields.iter().map(|field| field.data_key.as_str()).collect::<Vec<_>>(),
            ["Account", "Mena", "Debit", "Credit"]);
        form.update_from_response(LoadedFormRecord::from_position_response(HashMap::from([
            ("Account".into(), "123".into()), ("Mena".into(), "EUR".into()),
            ("Debit".into(), "10.50".into()), ("Credit".into(), "0".into()),
        ]), 1)).unwrap();
        assert_eq!(form.values[1], "EUR");
        form.set_field_value(1, "CZK".into());
        assert_eq!(form.values[1], "EUR");
        let schema = TableStructureResponse { columns, ..Default::default() };
        let saved = form.convert_save_data(&form.canonical_row_data().unwrap(), &schema).unwrap();
        assert!(!saved.contains_key("Mena"));
        for name in ["Debit", "Credit"] {
            let Some(Kind::Money(money)) = &saved[name].plain_value().unwrap().kind else { panic!("expected money"); };
            assert_eq!(money.currency, "EUR");
        }
        let mut default_form = form.clone();
        let mut default_group = default_form.money_groups[0].clone();
        default_group.fill = CurrencyFill::DefaultFromSource;
        default_group.currency = common::money_layout::CurrencyField::Column { name: "Mena".into(), editable: true };
        default_form.money_groups = vec![default_group.clone()];
        default_form.set_field_value(0, "456".into());
        assert_eq!(default_form.values[1], "EUR");
        let followed = common::money_layout::follow_source(default_group.fill, "EUR", true, "EUR", "456", Some("CZK"));
        default_form.apply_followed_currency(&default_group, followed);
        assert_eq!(&default_form.values[1..], ["EUR", "10.50", "0"]);
        form.set_field_value(0, "123/".into());
        assert_eq!(form.values[1], "");
        assert_eq!(form.values[2], "10.50");
        let group = form.money_groups[0].clone();
        let followed = common::money_layout::follow_source(group.fill, "", true,
            &form.paired_currencies["Mena"], "123/2", Some("CZK"));
        form.apply_followed_currency(&group, followed);
        assert_eq!(form.values[1], "CZK");
        assert_eq!(&form.values[2..], ["", ""]);
        form.values[2] = "5".into();
        form.set_field_value(0, String::new());
        assert_eq!(&form.values[1..], ["", "", ""]);
    }

    #[test]
    fn a_changed_currency_is_saved_together_with_its_unchanged_amount() {
        use common::proto::kompress::common::{CellKind, cell_value::Kind};
        use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
        let columns = ["Amount", "Mena", "Note"].map(|name| TableColumn {
            name: name.into(),
            field_type: if name == "Amount" { "money" } else { "text" }.into(),
            cell_kind: if name == "Amount" { CellKind::Money } else { CellKind::Text } as i32,
            currency_column: if name == "Amount" { "Mena" } else { "" }.into(),
            ..Default::default()
        }).to_vec();
        let fields = columns.iter().map(|column| FieldDefinition {
            original_display_name: column.name.clone(), display_name: column.name.clone(),
            data_key: column.name.clone(), field_type: common::field_type::FieldType::parse(&column.field_type).unwrap(),
            is_link: false, is_computed: false, link_target_table: None,
        }).collect();
        let schema = TableStructureResponse { columns, ..Default::default() };
        let mut form = FormState::new("books".into(), "invoice".into(), fields);
        form.id = 42;
        form.values = ["10.50", "EUR", "draft"].map(str::to_owned).to_vec();
        form.sync_baseline();
        let save = |form: &FormState| form.convert_save_data(&form.canonical_row_data().unwrap(), &schema).unwrap();

        form.set_field_value(2, "sent".into());
        assert_eq!(save(&form).into_keys().collect::<Vec<_>>(), ["Note"]);
        form.sync_baseline();
        form.set_field_value(1, "CZK".into());
        let saved = save(&form);
        assert_eq!(saved.len(), 2);
        assert!(saved.contains_key("Mena"));
        let Some(Kind::Money(money)) = &saved["Amount"].plain_value().unwrap().kind else { panic!("expected money") };
        assert_eq!((money.amount.as_str(), money.currency.as_str()), ("10.50", "CZK"));
    }

    #[test]
    fn fixed_currency_is_shown_but_never_written_or_passed_to_scripts() {
        use common::proto::kompress::table_structure::TableColumn;
        let columns = [TableColumn {
            name: "Amount".into(), field_type: "money".into(), currency: "EUR".into(), ..Default::default()
        }];
        let groups = common::money_layout::money_groups(&columns);
        let mut fields = vec![FieldDefinition {
            original_display_name: "Amount".into(), display_name: "Amount".into(), data_key: "Amount".into(),
            field_type: common::field_type::FieldType::Money,
            is_link: false, is_computed: false, link_target_table: None,
        }];
        let (_, fixed) = FormState::lay_out_money_fields(&mut fields, &groups);
        let mut form = FormState::new("books".into(), "journal".into(), fields);
        form.fixed_currencies = fixed;
        form.set_read_only_fields(vec![0]);
        form.update_from_response(LoadedFormRecord::from_position_response(HashMap::new(), 1)).unwrap();
        assert_eq!(form.values[0], "EUR");
        assert!(!form.canonical_row_data().unwrap().contains_key("__fixed_currency_EUR"));
        assert!(!form.script_row_data().unwrap().contains_key("__fixed_currency_EUR"));
        form.reset_to_empty();
        assert_eq!(form.values[0], "EUR");
    }

    #[test]
    fn sales_catalog_suggestions_follow_the_selected_table_and_store_stable_ids() {
        use common::proto::kompress::table_definition::{
            ColumnBehavior, ColumnDefinition, TableDetail,
        };

        let fields = [
            ("table_id", "sales_table_ref"),
            ("state_column_id", "sales_column_ref"),
            ("customer_column_id", "sales_column_ref"),
            ("total_column_id", "sales_column_ref"),
            ("notes", "text"),
        ]
        .into_iter()
        .map(|(key, kind)| {
            let mut field = semantic_field(kind);
            field.data_key = key.into();
            field
        })
        .collect();
        let mut form = FormState::new("sales".into(), "sales_rules".into(), fields);
        let tables = [(42, "Quotes", 9_007_199_254_740_993), (43, "Orders", 108)]
            .into_iter()
            .map(|(id, name, column_id)| TableDetail {
                id,
                name: name.into(),
                profile_name: "sales".into(),
                columns: vec![ColumnDefinition {
                    name: "Status".into(),
                    ..Default::default()
                }],
                column_behaviors: HashMap::from([("Status".into(), ColumnBehavior {
                    column_id,
                    ..Default::default()
                })]),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        form.set_catalog_suggestions(&tables);
        form.autocomplete_suggestions.push(Hit { id: 999, ..Default::default() });
        assert!(form.supports_suggestions(0));
        assert!(!form.supports_suggestions(4));
        for index in 1..=3 {
            assert!(form.fetch_suggestions_sync(index, "").is_empty());
        }
        let suggestions = form.fetch_suggestions_sync(0, "QUOTES");
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].display_text, "sales.Quotes");
        assert_eq!(suggestions[0].value_to_store, "42");
        form.accept_suggestion(0, 0, &suggestions[0], &SuggestionQuery::whole_field(""));
        assert_eq!(form.field_value(0), "42");
        assert_eq!(form.display_value(0), Some("sales.Quotes"));
        assert!(form.has_unsaved_changes());
        assert!(!form.link_display_map.contains_key(&0));
        for index in 1..=3 {
            let columns = form.fetch_suggestions_sync(index, "status");
            assert_eq!(columns.len(), 1);
            assert_eq!(columns[0].display_text, "sales.Quotes → Status");
            assert_eq!(columns[0].value_to_store, "9007199254740993");
        }
        form.set_field_value(1, "9007199254740993".into());
        assert_eq!(form.display_value(1), Some("sales.Quotes → Status"));
        form.set_field_value(0, "43".into());
        for index in 1..=3 {
            let columns = form.fetch_suggestions_sync(index, "");
            assert_eq!(columns.len(), 1);
            assert_eq!(columns[0].display_text, "sales.Orders → Status");
            assert_eq!(columns[0].value_to_store, "108");
            assert!(form.fetch_suggestions_sync(index, "quotes").is_empty());
        }
        assert_eq!(form.display_value(1), None);
        form.set_field_value(0, "invalid".into());
        assert!(form.fetch_suggestions_sync(1, "").is_empty());
        form.set_catalog_suggestions(&[]);
        assert!(form.fetch_suggestions_sync(0, "").is_empty());
    }

    #[test]
    fn bank_catalog_suggestions_follow_account_and_source_tables_with_renamed_fields() {
        use common::proto::kompress::table_definition::{
            ColumnBehavior, ColumnDefinition, TableDetail,
        };

        let tables = [(42, "Accounts", 9_007_199_254_740_993), (43, "Payments", 108)]
            .into_iter()
            .map(|(id, name, column_id)| TableDetail {
                id,
                name: name.into(),
                profile_name: "books".into(),
                columns: vec![ColumnDefinition { name: "Value".into(), ..Default::default() }],
                column_behaviors: HashMap::from([("Value".into(), ColumnBehavior {
                    column_id,
                    ..Default::default()
                })]),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        for (table, columns) in [
            ("bank_links", vec!["iban_column_id", "currency_column_id", "account_link_column_id"]),
            ("bank_sources", vec!["amount_column_id", "credit_column_id", "date_column_id",
                "reference_column_id", "counterparty_column_id", "account_column_id", "currency_column_id"]),
        ] {
            let mut fields = vec![semantic_field("bank_reconciliation_table_ref")];
            fields[0].data_key = "Selected table".into();
            fields.extend(columns.iter().map(|name| {
                let mut field = semantic_field("bank_reconciliation_column_ref");
                field.data_key = format!("Renamed {name}");
                field
            }));
            let mut form = FormState::new("books".into(), table.into(), fields);
            form.set_catalog_suggestions(&tables);
            form.autocomplete_suggestions.push(Hit { id: 999, ..Default::default() });
            for index in 1..form.fields.len() {
                assert!(form.supports_suggestions(index));
                assert!(form.fetch_suggestions_sync(index, "").is_empty());
            }
            let choices = form.fetch_suggestions_sync(0, "ACCOUNTS");
            assert_eq!(choices.len(), 1);
            form.accept_suggestion(0, 0, &choices[0], &SuggestionQuery::whole_field(""));
            assert_eq!(form.field_value(0), "42");
            assert_eq!(form.display_value(0), Some("books.Accounts"));
            for index in 1..form.fields.len() {
                let choices = form.fetch_suggestions_sync(index, "value");
                assert_eq!(choices.len(), 1);
                assert_eq!(choices[0].display_text, "books.Accounts → Value");
                assert_eq!(choices[0].value_to_store, "9007199254740993");
            }
            let choice = form.fetch_suggestions_sync(1, "")[0].clone();
            form.accept_suggestion(1, 0, &choice, &SuggestionQuery::whole_field(""));
            assert_eq!(form.field_value(1), "9007199254740993");
            assert_eq!(form.display_value(1), Some("books.Accounts → Value"));
            form.set_field_value(0, "43".into());
            assert_eq!(form.display_value(1), None);
            for index in 1..form.fields.len() {
                let choices = form.fetch_suggestions_sync(index, "");
                assert_eq!(choices.len(), 1);
                assert_eq!(choices[0].display_text, "books.Payments → Value");
                assert_eq!(choices[0].value_to_store, "108");
                assert!(form.fetch_suggestions_sync(index, "accounts").is_empty());
            }
            form.set_field_value(0, "invalid".into());
            assert!(form.fetch_suggestions_sync(1, "").is_empty());
            form.set_catalog_suggestions(&[]);
            assert!(form.fetch_suggestions_sync(0, "").is_empty());
        }
    }

    #[test]
    fn bank_choices_use_server_values_and_aliases() {
        use common::proto::kompress::table_definition::{
            ColumnBehavior, OptionValueAlias, TableDetail,
        };

        for (table, kind, value, alias) in [
            ("bank_links", "bank_reconciliation_bank", "fio", "Fio banka"),
            ("bank_sources", "bank_reconciliation_source_kind", "payment", "Payments"),
            ("bank_sources", "bank_reconciliation_flow", "debit_credit", "Debit / credit"),
        ] {
            let mut field = semantic_field(kind);
            field.data_key = "Renamed choice".into();
            let mut form = FormState::new("books".into(), table.into(), vec![field]);
            assert!(!form.supports_suggestions(0));
            form.set_catalog_suggestions(&[TableDetail {
                name: table.into(),
                profile_name: "books".into(),
                column_behaviors: HashMap::from([("Renamed choice".into(), ColumnBehavior {
                    option_value_aliases: vec![OptionValueAlias {
                        value: value.into(), alias: alias.into(),
                    }],
                    ..Default::default()
                })]),
                ..Default::default()
            }]);
            let choices = form.fetch_suggestions_sync(0, &alias.to_uppercase());
            assert_eq!(choices.len(), 1);
            assert_eq!(choices[0].display_text, alias);
            assert_eq!(choices[0].value_to_store, value);
            form.accept_suggestion(0, 0, &choices[0], &SuggestionQuery::whole_field(""));
            assert_eq!(form.field_value(0), value);
            assert_eq!(form.display_value(0), Some(alias));
            form.set_catalog_suggestions(&[]);
            assert!(!form.supports_suggestions(0));
        }
    }

    #[test]
    fn allowed_value_suggestions_use_server_aliases_and_owner_profile() {
        use common::proto::kompress::table_definition::{
            ColumnBehavior, OptionValueAlias, TableDetail,
        };

        let mut field = semantic_field("text");
        field.data_key = "kind".into();
        let mut form = FormState::new("sales".into(), "sales_rules".into(), vec![field]);
        let tables = [("other", vec!["Wrong"]), ("sales", vec!["Offer", "order"])]
            .into_iter()
            .map(|(profile, values)| TableDetail {
                name: "sales_rules".into(),
                profile_name: profile.into(),
                column_behaviors: HashMap::from([("kind".into(), ColumnBehavior {
                    option_value_aliases: values
                        .into_iter()
                        .map(|value| OptionValueAlias {
                            value: value.into(),
                            alias: value.into(),
                        })
                        .collect(),
                    ..Default::default()
                })]),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        form.set_catalog_suggestions(&tables);
        assert!(form.supports_suggestions(0));
        let suggestions = form.fetch_suggestions_sync(0, "offer");
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value_to_store, "Offer");
        assert_eq!(
            form.fetch_suggestions_sync(0, "ord")[0].value_to_store,
            "order",
        );
        assert_eq!(form.fetch_suggestions_sync(0, "").len(), 2);
        assert!(form.fetch_suggestions_sync(0, "quote").is_empty());
        assert!(form.fetch_suggestions_sync(0, "wrong").is_empty());
        form.accept_suggestion(0, 0, &suggestions[0], &SuggestionQuery::whole_field(""));
        assert_eq!(form.field_value(0), "Offer");
        form.set_catalog_suggestions(&[]);
        assert!(!form.supports_suggestions(0));
        assert!(form.fetch_suggestions_sync(0, "").is_empty());
    }

    #[test]
    fn missing_sales_allowed_values_do_not_invent_workflow_choices() {
        let mut form = FormState::new(
            "sales".into(),
            "sales_rules".into(),
            vec![semantic_field("sales_document_kind")],
        );
        form.set_catalog_suggestions(&[]);
        assert!(!form.supports_suggestions(0));
        assert!(form.fetch_suggestions_sync(0, "").is_empty());
    }

    fn semantic_field(data_type: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_type.to_string(),
            display_name: data_type.to_string(),
            data_key: data_type.to_string(),
            field_type: common::field_type::FieldType::parse(data_type).unwrap(),
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    #[test]
    fn module_read_only_values_and_links_survive_script_refresh_without_submission() {
        let mut link = semantic_field("bigint");
        link.data_key = "source".into();
        link.is_link = true;
        link.link_target_table = Some("sources".into());
        let mut state = FormState::new("books".into(), "module_rows".into(),
            vec![semantic_field("text"), semantic_field("numeric"), link]);
        state.set_read_only_fields(vec![1, 2]);
        state.set_table_scripts(Vec::new());
        state.values = vec!["editable".into(), "12".into(), "42".into()];
        assert!(state.is_computed_field(1));
        assert!(state.is_computed_field(2));
        assert_eq!(state.canonical_row_data().unwrap(),
            HashMap::from([("text".into(), "editable".into())]));
        state.set_table_scripts(Vec::new());
        assert!(state.is_computed_field(1));
        assert!(state.is_computed_field(2));
    }

    #[test]
    fn profile_reference_refresh_preserves_the_row_and_retargets_child_links() {
        use common::proto::kompress::table_definition::ChildReferenceDefinition;
        use common::proto::kompress::table_structure::TableColumn;

        let reference = |profile: &str, alias: &str, child: &str, link: &str| TableColumn {
            name: alias.to_string(),
            field_type: common::field_type::FieldType::ChildReference.to_string(),
            child_reference: Some(ChildReferenceDefinition {
                profile_name: profile.to_string(),
                table_name: child.to_string(),
                link_column: link.to_string(),
            }),
            ..Default::default()
        };
        let mut state = FormState::new(
            "books".to_string(), "customers".to_string(), vec![semantic_field("text")],
        );
        state.is_global = true;
        state.owner_profile = "shared".to_string();
        state.id = 42;
        state.record_revision = RecordRevision::try_from(7).ok();
        state.current_position = 3;
        state.loaded_position = 3;
        state.values[0] = "unsaved edit".to_string();
        state.baseline_values[0] = "original".to_string();
        state.has_unsaved_changes = true;
        state.refresh_child_references("books", &[
            reference("books", "Invoice records", "invoices", "customer"),
        ], &HashSet::new()).unwrap();
        let old_request = state.child_count_request.clone().unwrap();

        state.refresh_child_references("warehouse", &[
            reference("warehouse", "Outgoing", "shipments", "recipient"),
            reference("warehouse", "Hidden", "shipments", "sender"),
            reference("warehouse", "Returns", "returns", "customer"),
        ], &HashSet::from(["Hidden"])).unwrap();

        assert_eq!(state.profile_name, "books");
        assert_eq!(state.owner_profile, "shared");
        assert_eq!((state.id, state.record_revision), (42, RecordRevision::try_from(7).ok()));
        assert_eq!((state.current_position, state.loaded_position), (3, 3));
        assert_eq!(state.values[0], "unsaved edit");
        assert_eq!(state.baseline_values[0], "original");
        assert!(state.has_unsaved_changes());
        assert_eq!(state.fields.len(), 3);
        assert_eq!(state.child_reference_profile, "warehouse");
        assert_eq!(state.fields[1].data_key, "Outgoing");
        assert_eq!(state.fields[1].display_name, "Outgoing [ch]");
        assert!(state.fields[1].field_type.is_child_reference());
        assert_eq!(state.child_references[&1].child_table, "shipments");
        assert_eq!(state.child_references[&1].foreign_key, "recipient");
        assert_eq!(state.child_references[&2].child_table, "returns");
        assert_eq!(
            crate::pages::forms::definition::resolve(&state, 1).unwrap().path(),
            "warehouse/shipments",
        );
        assert!(!state.apply_child_reference_counts(&old_request, 42, vec![(1, Ok(99))]));

        state.refresh_child_references("shared", &[], &HashSet::new()).unwrap();
        assert_eq!(state.fields.len(), 1);
        assert_eq!(state.values, vec!["unsaved edit"]);
        assert_eq!(state.baseline_values, vec!["original"]);
        assert!(state.child_references.is_empty());
        assert!(state.child_count_request.is_none());
    }

    #[test]
    fn navigation_path_uses_the_profile_the_server_reported() {
        let shared_profile = "backend-owned-shared-profile";
        let mut via_palette =
            FormState::new("eco_test".to_string(), "a_tab1".to_string(), Vec::new());
        via_palette.owner_profile = shared_profile.to_string();
        assert_eq!(
            via_palette.navigation_path(),
            format!("{shared_profile}/a_tab1")
        );

        let mut via_continue =
            FormState::new(shared_profile.to_string(), "a_tab1".to_string(), Vec::new());
        via_continue.owner_profile = shared_profile.to_string();
        assert_eq!(
            via_continue.navigation_path(),
            format!("{shared_profile}/a_tab1")
        );

        // A table the server reports no differently keeps the profile it was
        // opened through, which is the same name.
        let scoped = FormState::new("eco_test".to_string(), "b_tab1".to_string(), Vec::new());
        assert_eq!(scoped.navigation_path(), "eco_test/b_tab1");
    }

    #[test]
    fn resetting_new_row_discards_pending_post_operation() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("text")],
        );
        state.pending_post_operation = Some(PostOperation::new());

        state.reset_to_empty();

        assert!(state.pending_post_operation.is_none());
    }

    #[test]
    fn loaded_journal_is_retained_until_the_form_resets() {
        let mut state = FormState::new(
            "profile".to_string(),
            "accounting_table".to_string(),
            Vec::new(),
        );
        state
            .update_from_response(LoadedFormRecord {
                version_review_token: "reviewed".into(),
                lookups_suspended: false,
                value_overrides: Vec::new(),
                data: HashMap::from([
                    ("id".to_string(), "9".to_string()),
                    ("row_revision".to_string(), "1".to_string()),
                ]),
                resolved_links: HashMap::new(),
                position: 1,
                journal_id: Some(42),
            })
            .expect("row should load");

        assert_eq!(state.journal_id, Some(42));
        assert_eq!(state.version_review_token, "reviewed");

        state.reset_to_empty();

        assert_eq!(state.journal_id, None);
        assert!(state.version_review_token.is_empty());
    }

    #[test]
    fn account_numbers_reach_the_server_as_digits() {
        let mut state = FormState::new(
            "profile".to_string(),
            "accounts".to_string(),
            vec![
                named_semantic_field("number", "account"),
                named_semantic_field("name", "text"),
            ],
        );

        assert_eq!(state.canonical_server_value(0, "311/40/2").unwrap(), "311402");
        assert_eq!(state.canonical_server_value(0, "311402").unwrap(), "311402");
        assert_eq!(state.canonical_server_value(0, "").unwrap(), "");
        assert!(state.canonical_server_value(0, "311a").is_err());
        assert_eq!(state.canonical_server_value(1, "A/B").unwrap(), "A/B");

        state.is_search = true;
        assert_eq!(state.canonical_server_value(0, "311/4").unwrap(), "311/4");
    }

    #[cfg(feature = "validation")]
    #[test]
    fn formatted_mask_is_applied_only_at_server_boundary() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![named_semantic_field("code", "text")],
        );
        let mask = DisplayMask::new("###/##/##", '#')
            .with_template('_')
            .with_storage_mode(MaskStorageMode::Formatted);
        state.set_validation_rules(
            vec![Some(
                ValidationConfigBuilder::new()
                    .with_display_mask(mask)
                    .build(),
            )],
            vec![None],
        );

        for (raw, stored) in [("ab", "ab"), ("abc", "abc/"), ("abcdefg", "abc/de/fg")] {
            state.values[0] = raw.to_string();
            assert_eq!(state.canonical_server_value(0, raw).unwrap(), stored);

            let row = HashMap::from([
                ("id".to_string(), "1".to_string()),
                ("row_revision".to_string(), "1".to_string()),
                ("code".to_string(), stored.to_string()),
            ]);
            state
                .update_from_response(LoadedFormRecord::from_position_response(row, 1))
                .unwrap();
            assert_eq!(state.values[0], raw);
        }
    }

    #[test]
    fn new_row_reuses_pending_post_operation_until_reset() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("text")],
        );

        let first = state.post_operation();
        let retry = state.post_operation();

        assert_eq!(retry, first);
    }

    fn named_semantic_field(data_key: &str, data_type: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_key.to_string(),
            display_name: data_key.to_string(),
            data_key: data_key.to_string(),
            field_type: common::field_type::FieldType::parse(data_type).unwrap(),
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    #[test]
    fn resolves_and_reports_every_supported_typed_field() {
        let cases = [
            ("date", "2026-07-20", ("Weekday", "Monday")),
            ("phone", "+421905123456", ("Country", "SK")),
            ("iban", "SK3112000000198742637541", ("Bank", "1200")),
            (
                "email_address",
                "user@example.com",
                ("Domain", "example.com"),
            ),
            ("credit_card", "4539571147647251", ("Card type", "Visa")),
            ("gtin_13", "1498279802125", ("Format", "GTIN-13")),
        ];

        for (data_type, value, expected_fact) in cases {
            let mut state = FormState::new(
                "profile".to_string(),
                "table".to_string(),
                vec![semantic_field(data_type)],
            );
            state.values[0] = value.to_string();

            let (_, rows) = state
                .semantic_data_menu(0)
                .unwrap_or_else(|| panic!("missing semantic menu for {data_type}"));

            assert!(rows.contains(&("Type".to_string(), data_type.to_string())));
            assert!(
                !rows
                    .iter()
                    .any(|(label, _)| label == "Status" || label == "Error")
            );
            assert!(rows.contains(&(expected_fact.0.to_string(), expected_fact.1.to_string())));
        }
    }

    #[test]
    fn email_domain_is_shown_only_for_a_valid_host() {
        for (address, domain) in [
            ("user@example.com", "example.com"),
            ("user@účtovníctvo.sk", "účtovníctvo.sk"),
            ("user@[127.0.0.1]", "[127.0.0.1]"),
        ] {
            assert_eq!(
                super::email_data_facts(address),
                vec![("Domain".to_string(), domain.to_string())]
            );
        }
        for address in ["not-an-email", "user@my_host.sk", "user@[127.0.0.256]"] {
            assert!(super::email_data_facts(address).is_empty(), "{address:?}");
        }
    }

    #[test]
    fn credit_card_menu_never_exposes_the_full_number() {
        let card_number = "4539571147647251";
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("credit_card")],
        );
        state.values[0] = card_number.to_string();

        let (_, rows) = state.semantic_data_menu(0).expect("credit-card data menu");

        assert!(!rows.iter().any(|(_, value)| value.contains(card_number)));
        assert!(rows.contains(&("Card type".to_string(), "Visa".to_string())));
    }

    #[test]
    fn authenticated_country_configures_phone_and_extension_group() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![
                named_semantic_field("work_phone", "phone"),
                named_semantic_field("work_phone_ext", "phone_extension"),
            ],
        );
        state.set_user_preferences(
            Some("Europe/Bratislava".to_string()),
            Some("sk".to_string()),
        );

        assert_eq!(state.phone_country, Some(PhoneNumberCountry::SK));
        assert!(matches!(
            state.field_semantics[0],
            Some(ClientFieldSemantic::Phone(phone))
                if phone.default_country() == Some(PhoneNumberCountry::SK)
        ));
        assert!(matches!(
            state.field_semantics[1],
            Some(ClientFieldSemantic::PhoneExtension(_))
        ));
        assert_eq!(
            state.field_visibility(1, FieldVisibilityContext::new(Some(0))),
            FieldVisibility::Hidden
        );

        state.values[0] = "0905 123 456".to_string();
        assert_eq!(
            state.field_visibility(1, FieldVisibilityContext::new(Some(0))),
            FieldVisibility::Visible
        );
        assert_eq!(
            state.field_visibility(1, FieldVisibilityContext::new(None)),
            FieldVisibility::Hidden
        );

        state.values[1] = "123".to_string();
        assert_eq!(
            state.field_visibility(1, FieldVisibilityContext::new(None)),
            FieldVisibility::Visible
        );

        let (_, rows) = state.semantic_data_menu(0).expect("phone data menu");
        assert!(rows.contains(&("Country".to_string(), "SK".to_string())));
        assert!(
            !rows
                .iter()
                .any(|(label, _)| label == "Status" || label == "Error")
        );
    }

    #[test]
    fn authenticated_timezone_is_reported_for_instant_fields() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("instant")],
        );
        state.set_user_preferences(
            Some("Europe/Bratislava".to_string()),
            Some("SK".to_string()),
        );
        state.values[0] = "2026-07-20 13:00:00".to_string();

        let (_, rows) = state.semantic_data_menu(0).expect("instant data menu");

        assert!(rows.contains(&("Timezone".to_string(), "Europe/Bratislava".to_string())));
        assert!(
            !rows
                .iter()
                .any(|(label, _)| label == "Status" || label == "Error")
        );
    }

    #[test]
    fn accepted_revisions_and_changes_are_available_in_the_data_menu() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer".to_string(),
                field_type: common::field_type::FieldType::BigInt,
                is_link: true,
                is_computed: false,
                link_target_table: Some("customers".to_string()),
            }],
        );
        state.link_modes.insert("customer".to_string(), LinkMode::Copied);
        let (_, rows) = state.semantic_data_menu(0).expect("unresolved link data menu");
        assert!(rows.contains(&("Link mode".to_string(), "COPIED".to_string())));
        state.resolved_links.insert(
            "customer".to_string(),
            common::proto::kompress::tables_data::ResolvedTableLink {
                id: 7,
                accepted: None,
                effective: Some(
                    common::proto::kompress::tables_data::ResolvedLinkValues {
                        source_revision: 2,
                        data: HashMap::from([("vat".to_string(), "123".to_string())]),
                        ..Default::default()
                    },
                ),
                status: common::proto::kompress::tables_data::ResolvedTableLinkStatus::Superseded
                    as i32,
                available_update: Some(
                    common::proto::kompress::tables_data::ResolvedTableLinkUpdate {
                        source_revision: 7,
                        data: HashMap::from([("vat".to_string(), "456".to_string())]),
                        changed_fields: vec!["vat".to_string()],
                        ..Default::default()
                    },
                ),
            },
        );

        let (_, rows) = state.semantic_data_menu(0).expect("link data menu");

        assert!(rows.contains(&("Accepted revision".to_string(), "2".to_string())));
        assert!(rows.contains(&("Current revision".to_string(), "7".to_string())));
        assert!(rows.contains(&("vat changed".to_string(), "123 → 456".to_string())));

        state.link_modes.insert("customer".to_string(), LinkMode::Lookup);
        let (_, lookup_rows) = state.semantic_data_menu(0).expect("lookup data menu");
        assert!(lookup_rows.contains(&("Link mode".to_string(), "LOOKUP".to_string())));
        assert!(lookup_rows.contains(&("vat".to_string(), "123".to_string())));
        assert!(!lookup_rows.iter().any(|(label, value)|
            label == "Accepted revision" || label == "Current revision" || label == "vat changed"
                || value == "Source changed"));
        let link = state.resolved_links.get_mut("customer").unwrap();
        link.accepted = link.effective.clone();
        let live = link.effective.as_mut().unwrap();
        live.source_revision = 7;
        live.data.insert("vat".into(), "456".into());
        live.data.insert("quantity".into(), "95".into());
        let (_, lookup_rows) = state.semantic_data_menu(0).expect("lookup accepted values");
        assert!(lookup_rows.contains(&row("Accepted revision", "2")));
        assert!(lookup_rows.contains(&row("vat changed", "123 → 456")));
        assert!(lookup_rows.contains(&row("quantity", "95")));

        let link = state.resolved_links.get_mut("customer").unwrap();
        link.status = common::proto::kompress::tables_data::ResolvedTableLinkStatus::Deleted as i32;
        link.available_update = None;
        let (_, deleted_rows) = state.semantic_data_menu(0).expect("deleted link data menu");
        assert!(deleted_rows.contains(&("Status".to_string(), "Current row deleted".to_string(),)));
        assert!(
            !deleted_rows
                .iter()
                .any(|(label, _)| label == "Current revision")
        );
    }

    #[test]
    fn client_instant_has_fixed_compact_and_formatted_capacities() {
        let semantic = ClientFieldSemantic::Jiff(
            JiffFieldType::Instant { precision: 3 }.with_date_order(JiffDateOrder::YearMonthDay),
            Default::default(),
            None,
            None,
        );

        assert!(
            !semantic
                .input_capacity("20260720123456789")
                .unwrap()
                .is_exceeded()
        );
        assert!(
            semantic
                .input_capacity("202607201234567890")
                .unwrap()
                .is_exceeded()
        );
        assert!(
            !semantic
                .input_capacity("2026-07-20 12:34:56.123")
                .unwrap()
                .is_exceeded()
        );
        assert!(
            semantic
                .input_capacity("2026-07-20 12:34:56.1234")
                .unwrap()
                .is_exceeded()
        );
    }

    #[test]
    fn configured_today_word_in_a_date_field_becomes_today_only_with_a_known_timezone() {
        let words = kompress_app::date_words::DateWords::from_config(
            "[date_words]\ntoday = [\"today\", \"dnes\"]",
        )
        .unwrap();
        let date = JiffFieldType::Date.with_date_order(JiffDateOrder::DayMonthYear);
        let known = ClientFieldSemantic::Jiff(date, words.clone(), Some("UTC".to_string()), None);
        let today = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
        let shown = date.presentation_value(&today.to_string()).unwrap();
        for word in ["dnes", "today"] {
            assert_eq!(
                known.normalize_value(word, word.len()),
                Some((shown.clone(), shown.chars().count()))
            );
        }

        let unconfigured =
            ClientFieldSemantic::Jiff(date, Default::default(), Some("UTC".to_string()), None);
        assert_eq!(unconfigured.normalize_value("dnes", 4), None);

        let unknown = ClientFieldSemantic::Jiff(date, words.clone(), None, None);
        assert_eq!(unknown.normalize_value("dnes", 4), None);
        assert_eq!(unknown.display_value("dnes"), "dnes");
        let hints = unknown
            .diagnostics("dnes")
            .into_iter()
            .map(|diagnostic| diagnostic.message)
            .collect::<Vec<_>>();
        assert_eq!(hints, [kompress_app::date_words::TODAY_WORD_HINT]);

        let instant = ClientFieldSemantic::Jiff(
            JiffFieldType::Instant { precision: 0 }.with_date_order(JiffDateOrder::DayMonthYear),
            words,
            Some("UTC".to_string()),
            None,
        );
        assert_eq!(instant.normalize_value("dnes", 4), None);
    }

    #[test]
    fn a_day_and_month_take_the_year_of_the_accounting_period() {
        let business = kompress_app::short_date::AccountingYear::new(
            "2025-07-01".parse().unwrap(),
            "2026-06-30".parse().unwrap(),
        );
        let date = JiffFieldType::Date.with_date_order(JiffDateOrder::DayMonthYear);
        let field = ClientFieldSemantic::Jiff(date, Default::default(), None, business);
        assert_eq!(field.display_value("0101"), "01-01-2026");
        assert!(field.diagnostics("0101").is_empty());
        assert_eq!(field.canonical_value("0101").unwrap(), "2026-01-01");
        assert_eq!(field.canonical_value("0108").unwrap(), "2025-08-01");
        assert_eq!(field.canonical_value("01012012").unwrap(), "2012-01-01");

        let hints = field
            .diagnostics("2902")
            .into_iter()
            .map(|diagnostic| diagnostic.message)
            .collect::<Vec<_>>();
        assert_eq!(hints, [kompress_app::short_date::NOT_IN_PERIOD_HINT]);
        assert!(field.canonical_value("2902").is_err());

        let month_first = JiffFieldType::Date.with_date_order(JiffDateOrder::YearMonthDay);
        let field = ClientFieldSemantic::Jiff(month_first, Default::default(), None, business);
        assert_eq!(field.canonical_value("0801").unwrap(), "2025-08-01");

        let without_period = ClientFieldSemantic::Jiff(date, Default::default(), None, None);
        assert!(without_period.canonical_value("0101").is_err());
        assert!(!without_period.diagnostics("0101").is_empty());
    }

    #[test]
    fn accounting_period_menu_keeps_the_id_and_clears_details_on_navigation() {
        use common::proto::kompress::accounting::{AccountingPeriod, AccountingPeriodStatus};
        let mut field = semantic_field("bigint");
        field.data_key = "accounting_period_id".into();
        let mut state = FormState::new("rok_2017".into(), "journal_books".into(), vec![field]);
        state.values[0] = "42".into();
        state.set_accounting_period_details(AccountingPeriod {
            id: 42, profile_name: "rok_2017".into(), period_start: "2017-12-01".into(),
            period_end: "2017-12-31".into(), status: AccountingPeriodStatus::Open.into(), ..Default::default()
        }).unwrap();
        let (_, rows) = state.semantic_data_menu(0).unwrap();
        assert!(rows.contains(&("Start".into(), "2017-12-01".into())));
        assert!(rows.contains(&("End".into(), "2017-12-31".into())));
        assert!(rows.contains(&("Status".into(), "Open".into())));
        assert_eq!(state.values[0], "42");
        assert!(state.link_display_map.is_empty());
        state.update_from_response(LoadedFormRecord::from_position_response(HashMap::from([
            ("id".into(), "2".into()), ("accounting_period_id".into(), "43".into()),
        ]), 2)).unwrap();
        let (_, rows) = state.semantic_data_menu(0).unwrap();
        assert!(rows.contains(&("ID".into(), "43".into())));
        assert!(rows.contains(&("Details".into(), "Unavailable".into())));
        assert!(!rows.iter().any(|(key, _)| key == "Start"));
    }

    #[test]
    fn accounting_period_menu_rejects_mismatched_or_invalid_details() {
        use common::proto::kompress::accounting::{AccountingPeriod, AccountingPeriodStatus};
        let mut field = semantic_field("bigint");
        field.data_key = "accounting_period_id".into();
        let mut state = FormState::new("rok_2017".into(), "journal_books".into(), vec![field.clone()]);
        state.values[0] = "42".into();
        let period = AccountingPeriod {
            id: 42, profile_name: "rok_2017".into(), period_start: "2017-12-01".into(),
            period_end: "2017-12-31".into(), status: AccountingPeriodStatus::Closed.into(), ..Default::default()
        };
        for invalid in [
            AccountingPeriod { id: 43, ..period.clone() },
            AccountingPeriod { profile_name: "another_profile".into(), ..period.clone() },
            AccountingPeriod { status: 99, ..period.clone() },
            AccountingPeriod { period_end: "2017-11-30".into(), ..period.clone() },
        ] {
            assert!(state.set_accounting_period_details(invalid).is_err());
            assert!(!state.semantic_data_menu(0).unwrap().1.iter().any(|(key, _)| key == "Start"));
        }
        state.set_accounting_period_details(period).unwrap();
        assert!(state.semantic_data_menu(0).unwrap().1.contains(&("Status".into(), "Closed".into())));
        state.clear_accounting_period_details();
        assert!(!state.semantic_data_menu(0).unwrap().1.iter().any(|(key, _)| key == "Start"));
        let other = FormState::new("rok_2017".into(), "another_table".into(), vec![field]);
        assert_eq!(other.pending_accounting_period_id(), None);
        assert_eq!(other.semantic_data_menu(0).unwrap().1, vec![("Type".into(), "bigint".into())]);
    }

    #[test]
    fn plain_field_menu_falls_back_to_the_column_type() {
        let state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("money")],
        );

        let (title, rows) = state.semantic_data_menu(0).expect("plain-field data menu");

        assert_eq!(title, "money");
        assert_eq!(rows, vec![("Type".to_string(), "money".to_string())]);
    }

    #[test]
    fn plain_field_menu_does_not_echo_the_entered_value() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![semantic_field("boolean")],
        );
        state.values[0] = "true".to_string();

        let (_, rows) = state.semantic_data_menu(0).expect("boolean data menu");

        assert_eq!(rows, vec![("Type".to_string(), "boolean".to_string())]);
    }

    #[test]
    fn forms_start_in_normal_mode() {
        let state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Name".to_string(),
                display_name: "Name".to_string(),
                data_key: "name".to_string(),
                field_type: common::field_type::FieldType::Text,
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        assert_eq!(state.current_mode(), AppMode::Nor);
    }

    #[cfg(feature = "validation")]
    #[test]
    fn max_input_width_uses_validation_max_limit() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Code".to_string(),
                display_name: "Code".to_string(),
                data_key: "code".to_string(),
                field_type: common::field_type::FieldType::Text,
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        state.set_validation_rules(
            vec![None],
            vec![Some(
                common::proto::kompress::table_validation::FieldValidation {
                    data_key: "code".to_string(),
                    limits: Some(common::proto::kompress::table_validation::CharacterLimits {
                        min: 0,
                        max: 12,
                        warn_at: None,
                        count_mode: common::proto::kompress::table_validation::CountMode::Chars
                            as i32,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: false,
                    locked: false,
                    required_by: Vec::new(),
                },
            )],
        );

        assert_eq!(state.max_input_width_for_field(0), Some(12));
    }

    #[cfg(feature = "validation")]
    #[test]
    fn max_input_width_includes_mask_literals() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Phone".to_string(),
                display_name: "Phone".to_string(),
                data_key: "phone".to_string(),
                field_type: common::field_type::FieldType::Text,
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        state.set_validation_rules(
            vec![None],
            vec![Some(
                common::proto::kompress::table_validation::FieldValidation {
                    data_key: "phone".to_string(),
                    limits: Some(common::proto::kompress::table_validation::CharacterLimits {
                        min: 0,
                        max: 10,
                        warn_at: None,
                        count_mode: common::proto::kompress::table_validation::CountMode::Chars
                            as i32,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: Some(common::proto::kompress::table_validation::DisplayMask {
                        pattern: "(###) ###-####".to_string(),
                        input_char: "#".to_string(),
                        template_char: None,
                        storage_mode: None,
                    }),
                    required: false,
                    locked: false,
                    required_by: Vec::new(),
                },
            )],
        );

        assert_eq!(state.max_input_width_for_field(0), Some(14));
    }

    #[cfg(feature = "validation")]
    #[test]
    fn max_input_width_ignores_unbounded_validation_limit() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Code".to_string(),
                display_name: "Code".to_string(),
                data_key: "code".to_string(),
                field_type: common::field_type::FieldType::Text,
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        state.set_validation_rules(
            vec![None],
            vec![Some(
                common::proto::kompress::table_validation::FieldValidation {
                    data_key: "code".to_string(),
                    limits: Some(common::proto::kompress::table_validation::CharacterLimits {
                        min: 0,
                        max: 0,
                        warn_at: None,
                        count_mode: common::proto::kompress::table_validation::CountMode::Chars
                            as i32,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: false,
                    locked: false,
                    required_by: Vec::new(),
                },
            )],
        );

        assert_eq!(state.max_input_width_for_field(0), None);
    }

    #[test]
    fn reverting_edit_to_baseline_clears_unsaved_marker() {
        let mut state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Name".to_string(),
                display_name: "Name".to_string(),
                data_key: "name".to_string(),
                field_type: common::field_type::FieldType::Text,
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        // Load a record so "Alice" becomes the saved baseline.
        state.values[0] = "Alice".to_string();
        state.sync_baseline();
        assert!(!state.has_unsaved_changes());

        // Editing away from the baseline shows the marker.
        state.set_field_value(0, "Bob".to_string());
        assert!(state.has_unsaved_changes());

        // Reverting back to the baseline clears it again.
        state.set_field_value(0, "Alice".to_string());
        assert!(!state.has_unsaved_changes());
    }

    #[test]
    fn link_fields_expose_canvas_suggestions_and_store_selected_id() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer_id".to_string(),
                field_type: common::field_type::FieldType::BigInt,
                is_link: true,
                is_computed: false,
                link_target_table: Some("customer".to_string()),
            }],
        );
        state.autocomplete_suggestions = vec![Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"name":"Acme"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        }];

        let suggestions = state.fetch_suggestions_sync(0, "ac");
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value_to_store, "42");

        let cursor = state.accept_suggestion(
            0,
            0,
            &SuggestionItem::new("Acme:42", "42"),
            &SuggestionQuery::whole_field("ac"),
        );

        assert_eq!(cursor, 2);
        assert_eq!(state.field_value(0), "42");
        assert_eq!(state.display_value(0), Some("Acme:42"));
        assert!(state.has_unsaved_changes());
    }

    #[test]
    fn additional_link_display_values_populate_read_only_fields() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "customer".to_string(),
                    display_name: "customer".to_string(),
                    data_key: "customer_id".to_string(),
                    field_type: common::field_type::FieldType::BigInt,
                    is_link: true,
                    is_computed: false,
                    link_target_table: Some("customer".to_string()),
                },
                FieldDefinition {
                    original_display_name: "long_name".to_string(),
                    display_name: "long_name [link]".to_string(),
                    data_key: "__link_display_customer_id_1".to_string(),
                    field_type: common::field_type::FieldType::Text,
                    is_link: false,
                    is_computed: true,
                    link_target_table: None,
                },
            ],
        );
        state.set_reference_displays(vec![ReferenceDisplayFields {
            reference_field: 0,
            read_only_fields: vec![1],
        }]);
        state.set_table_scripts(Vec::new());
        state.autocomplete_suggestions = vec![Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"short_name":"ACME","long_name":"Acme Corporation"}"#
                .to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["ACME".to_string(), "Acme Corporation".to_string()],
            row_display_columns: vec!["short_name".to_string(), "long_name".to_string()],
            position: None,
            ..Default::default()
        }];

        state.accept_suggestion(
            0,
            0,
            &SuggestionItem::new("ACME Acme Corporation:42", "42"),
            &SuggestionQuery::whole_field("acme"),
        );

        assert_eq!(state.field_value(0), "42");
        assert_eq!(state.display_value(0), Some("ACME:42"));
        assert_eq!(state.field_value(1), "Acme Corporation");
        assert!(state.is_computed_field(1));
        assert_eq!(state.field_name(1), "long_name [link]");
        assert_eq!(
            state.canonical_row_data().unwrap(),
            HashMap::from([("customer_id".to_string(), "42".to_string())])
        );

        state.set_field_value(0, String::new());
        assert_eq!(state.field_value(1), "");
    }

    #[test]
    fn quantity_ledger_field_remains_auto_and_is_not_submitted() {
        let mut state = FormState::new(
            "profile".to_string(),
            "products".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "name".to_string(),
                    display_name: "name".to_string(),
                    data_key: "name".to_string(),
                    field_type: common::field_type::FieldType::Text,
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
                FieldDefinition {
                    original_display_name: "stock".to_string(),
                    display_name: "stock [auto]".to_string(),
                    data_key: "stock".to_string(),
                    field_type: common::field_type::FieldType::Int,
                    is_link: false,
                    is_computed: true,
                    link_target_table: None,
                },
            ],
        );
        state.set_quantity_ledger_fields(vec![1]);
        state.set_table_scripts(Vec::new());

        assert_eq!(state.field_value(1), "0");
        assert!(state.is_computed_field(1));
        assert_eq!(state.field_name(1), "stock [auto]");

        state.set_field_value(0, "Widget".to_string());
        assert_eq!(
            state.canonical_row_data().unwrap(),
            HashMap::from([("name".to_string(), "Widget".to_string())])
        );

        state.reset_to_empty();
        assert_eq!(state.field_value(0), "");
        assert_eq!(state.field_value(1), "0");
        assert!(!state.has_unsaved_changes());
    }

    #[test]
    fn link_display_survives_reloading_the_record() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer_id".to_string(),
                field_type: common::field_type::FieldType::BigInt,
                is_link: true,
                is_computed: false,
                link_target_table: Some("customer".to_string()),
            }],
        );

        // The user picks "Acme" from the picker: the id is stored, the name is shown.
        state.accept_suggestion(
            0,
            0,
            &SuggestionItem::new("Acme:42", "42"),
            &SuggestionQuery::whole_field("ac"),
        );
        assert_eq!(state.get_display_value_for_field(0), "Acme:42");

        // Navigate away and back: the server sends the raw foreign key.
        let mut row = std::collections::HashMap::new();
        row.insert("id".to_string(), "7".to_string());
        row.insert("customer_id".to_string(), "42".to_string());
        state
            .update_from_response(super::LoadedFormRecord::from_position_response(row, 1))
            .unwrap();

        // The loaded record names the link's target table and id, so the
        // referenced row can be looked up.
        let pending = state.pending_link_hydrations();
        assert_eq!(
            pending,
            vec![super::PendingLinkHydration {
                field_index: 0,
                table_name: "customer".to_string(),
                id: 42,
            }]
        );

        // Applying what that lookup returns restores the name.
        state.apply_link_hydration(0, &["Acme".to_string()], 42);

        assert_eq!(state.field_value(0), "42");
        assert_eq!(state.get_display_value_for_field(0), "Acme:42");
    }

    #[test]
    fn loaded_link_projections_use_saved_data_without_another_lookup() {
        use common::proto::kompress::tables_data::{
            ResolvedLinkValues, ResolvedTableLink, ResolvedTableLinkStatus, ResolvedTableLinkUpdate,
        };

        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "customer".to_string(),
                    display_name: "customer".to_string(),
                    data_key: "customer_id".to_string(),
                    field_type: common::field_type::FieldType::BigInt,
                    is_link: true,
                    is_computed: false,
                    link_target_table: Some("customer".to_string()),
                },
                semantic_field("text"),
            ],
        );
        state.set_link_projection_fields(HashMap::from([
            (0, vec![(1, "vat".to_string())]),
        ]));
        let mut record = LoadedFormRecord::from_position_response(HashMap::from([
            ("id".to_string(), "7".to_string()),
            ("customer_id".to_string(), "42".to_string()),
        ]), 1);
        record.resolved_links.insert("customer_id".to_string(), ResolvedTableLink {
            id: 42,
            accepted: None,
            effective: Some(ResolvedLinkValues {
                source_revision: 2,
                data: HashMap::from([("vat".to_string(), "123".to_string())]),
                row_display_values: vec!["Acme".to_string()],
                ..Default::default()
            }),
            status: ResolvedTableLinkStatus::Superseded as i32,
            available_update: Some(ResolvedTableLinkUpdate {
                source_revision: 3,
                data: HashMap::from([("vat".to_string(), "456".to_string())]),
                ..Default::default()
            }),
        });

        state.update_from_response(record).unwrap();

        assert_eq!(state.field_value(1), "123");
        assert_eq!(state.get_display_value_for_field(0), "Acme:42");
        assert!(state.pending_link_hydrations().is_empty());

        state.link_modes.insert("customer_id".to_string(), LinkMode::Copied);
        state.link_display_map.clear();
        assert_eq!(state.pending_link_hydrations()[0].id, 42);
        state.link_modes.insert("customer_id".to_string(), LinkMode::Lookup);
        assert_eq!(state.pending_link_hydrations()[0].id, 42);
        state.link_modes.insert("customer_id".to_string(), LinkMode::Copied);

        state.set_field_value(0, "43".to_string());
        state.apply_link_hydration(0, &["Other".to_string()], 43);

        assert_eq!(state.field_value(1), "");
        assert_eq!(state.pending_link_hydrations(), vec![super::PendingLinkHydration {
            field_index: 0,
            table_name: "customer".to_string(),
            id: 43,
        }]);
    }

    #[test]
    fn restricted_link_projections_preserve_omitted_values_without_another_lookup() {
        use common::proto::kompress::tables_data::{
            ResolvedLinkValues, ResolvedTableLink, ResolvedTableLinkStatus,
        };

        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "customer".to_string(),
                    display_name: "customer".to_string(),
                    data_key: "customer_id".to_string(),
                    field_type: common::field_type::FieldType::BigInt,
                    is_link: true,
                    is_computed: false,
                    link_target_table: Some("customer".to_string()),
                },
                semantic_field("text"),
            ],
        );
        state.set_link_projection_fields(HashMap::from([
            (0, vec![(1, "vat".to_string())]),
        ]));

        for source_value in [None, Some(""), Some("456")] {
            let mut record = LoadedFormRecord::from_position_response(HashMap::from([
                ("id".to_string(), "7".to_string()),
                ("customer_id".to_string(), "42".to_string()),
                ("text".to_string(), "123".to_string()),
            ]), 1);
            record.resolved_links.insert("customer_id".to_string(), ResolvedTableLink {
                id: 42,
                effective: Some(ResolvedLinkValues {
                    source_revision: 2,
                    data: source_value
                        .map(|value| ("vat".to_string(), value.to_string()))
                        .into_iter()
                        .collect(),
                    row_display_values: vec!["Acme".to_string()],
                    ..Default::default()
                }),
                status: ResolvedTableLinkStatus::Restricted as i32,
                ..Default::default()
            });

            state.update_from_response(record).unwrap();

            assert_eq!(state.field_value(1), source_value.unwrap_or("123"));
            assert_eq!(state.get_display_value_for_field(0), "Acme:42");
            assert!(state.pending_link_hydrations().is_empty());
        }
    }

    fn projected_customer_form() -> FormState {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "customer".to_string(),
                    display_name: "customer".to_string(),
                    data_key: "customer_id".to_string(),
                    field_type: common::field_type::FieldType::BigInt,
                    is_link: true,
                    is_computed: false,
                    link_target_table: Some("customer".to_string()),
                },
                semantic_field("text"),
            ],
        );
        state.set_link_projection_fields(HashMap::from([
            (0, vec![(1, "vat".to_string())]),
        ]));
        state.update_from_response(LoadedFormRecord::from_position_response(HashMap::from([
            ("id".to_string(), "7".to_string()),
            ("customer_id".to_string(), "42".to_string()),
            ("text".to_string(), "123".to_string()),
        ]), 1)).unwrap();
        state
    }

    #[test]
    fn missing_copies_and_held_lookups_never_hydrate_from_the_live_product() {
        let mut state = projected_customer_form();
        state.link_modes.insert("customer_id".into(), LinkMode::Copied);
        assert!(state.pending_link_hydrations().is_empty());
        state.link_modes.insert("customer_id".into(), LinkMode::Lookup);
        assert_eq!(state.pending_link_hydrations()[0].id, 42);
        state.lookups_suspended = true;
        assert!(state.pending_link_hydrations().is_empty());
        state.set_field_value(0, "43".into());
        state.apply_link_projection_hydration(0, 42, &HashMap::from([("vat".into(), "999".into())]));
        assert_eq!(state.field_value(0), "42");
        assert_eq!(state.field_value(1), "123");
        state.reset_to_empty();
        assert!(!state.lookups_suspended);
    }

    #[test]
    fn lookup_hydration_keeps_an_independently_copied_field() {
        use kompress_app::field_info::{ColumnLinkMode, LinkedValueSource};
        let mut state = projected_customer_form();
        state.link_modes.insert("customer_id".into(), LinkMode::Lookup);
        let mut info = plain_column_info("text");
        info.linked_value = Some(LinkedValueSource {
            link_column: "customer_id".into(),
            source_column: "vat".into(),
            source_table: Some("customer".into()),
            mode: Some(ColumnLinkMode::Copied),
            overridable: false,
            source_script: None,
        });
        with_info(&mut state, info);

        let live = HashMap::from([("vat".into(), "456".into())]);
        state.apply_link_projection_hydration(0, 42, &live);
        assert_eq!(state.field_value(1), "123");

        state.set_field_value(0, "43".into());
        state.apply_link_projection_hydration(0, 43, &live);
        assert_eq!(state.field_value(1), "456");
    }

    #[test]
    fn changed_links_load_their_projections_and_ignore_stale_rows() {
        let mut state = projected_customer_form();
        let (loads, _) = state.begin_link_projection_loads();
        assert!(loads.is_empty(), "a loaded row already shows its link's projections");

        state.set_field_value(0, "43".to_string());
        let (loads, cleared) = state.begin_link_projection_loads();
        assert!(!cleared);
        assert_eq!(loads, vec![super::PendingLinkHydration {
            field_index: 0,
            table_name: "customer".to_string(),
            id: 43,
        }]);
        assert!(state.begin_link_projection_loads().0.is_empty(), "a running load is not repeated");

        let stale = HashMap::from([("vat".to_string(), "111".to_string())]);
        assert!(!state.finish_link_projection_load(0, 42, Some(&stale)));
        let current = HashMap::from([("vat".to_string(), "999".to_string())]);
        assert!(state.finish_link_projection_load(0, 43, Some(&current)));

        assert_eq!(state.field_value(1), "999");
        assert!(state.begin_link_projection_loads().0.is_empty());
    }

    #[test]
    fn failed_projection_loads_wait_for_another_link_and_empty_links_clear() {
        let mut state = projected_customer_form();
        state.set_field_value(0, "43".to_string());
        let _ = state.begin_link_projection_loads();

        assert!(!state.finish_link_projection_load(0, 43, None));
        assert!(state.begin_link_projection_loads().0.is_empty(), "a failed row is not retried");

        state.values[0] = String::new();
        state.values[1] = "999".to_string();
        let (loads, cleared) = state.begin_link_projection_loads();

        assert!(loads.is_empty());
        assert!(cleared);
        assert_eq!(state.field_value(1), "");
    }

    #[test]
    fn saved_linked_values_fill_shown_fields_and_feed_hidden_ones_to_scripts() {
        let mut state = projected_customer_form();
        state.linked_value_sources = vec![kompress_app::scripts::LinkedValueSource {
            link_column: "customer_id".to_string(),
            target_table: "customer".to_string(),
            columns: [("text", "vat"), ("discount", "discount")]
                .map(|(output, source)| kompress_app::scripts::CopiedColumn {
                    output: output.to_string(),
                    source: source.to_string(),
                    overridable: false,
                })
                .to_vec(),
        }];
        state.set_field_value(0, "43".to_string());
        let _ = state.begin_link_projection_loads();

        state.apply_saved_linked_values(HashMap::from([
            ("text".to_string(), "999".to_string()),
            ("discount".to_string(), "10".to_string()),
        ]));

        assert_eq!(state.field_value(1), "999");
        assert_eq!(state.script_row_data().unwrap()["discount"], "10");
        assert!(!state.finish_link_projection_load(0, 43, Some(&HashMap::new())), "the save's values win");
        assert!(state.begin_link_projection_loads().0.is_empty());

        state.set_field_value(0, "44".to_string());
        assert!(!state.script_row_data().unwrap().contains_key("discount"), "another link drops them");
    }

    #[test]
    fn a_loaded_hidden_copy_leaves_the_background_load_of_the_shown_one_running() {
        let mut state = projected_customer_form();
        state.set_field_value(0, "43".to_string());
        let (loads, _) = state.begin_link_projection_loads();
        assert_eq!(loads.len(), 1);

        state.apply_saved_linked_values(HashMap::from([("discount".to_string(), "10".to_string())]));

        let linked = HashMap::from([("vat".to_string(), "999".to_string())]);
        assert!(state.finish_link_projection_load(0, 43, Some(&linked)));
        assert_eq!(state.field_value(1), "999");
        assert_eq!(state.script_row_data().unwrap()["discount"], "10");
    }

    #[test]
    fn a_manual_copy_survives_link_changes_and_can_reset_even_at_the_same_value() {
        use common::proto::kompress::common::{CellKind, cell_value::Kind, cell_write::Operation};
        use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
        use common::proto::kompress::tables_data::{OverrideSource, ValueOverride};
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "customer".to_string(),
                    display_name: "customer".to_string(),
                    data_key: "customer_id".to_string(),
                    field_type: common::field_type::FieldType::BigInt,
                    is_link: true,
                    is_computed: false,
                    link_target_table: Some("customer".to_string()),
                },
                semantic_field("text"),
            ],
        );
        state.linked_value_sources = vec![kompress_app::scripts::LinkedValueSource {
            link_column: "customer_id".to_string(),
            target_table: "customer".to_string(),
            columns: vec![kompress_app::scripts::CopiedColumn {
                output: "text".to_string(),
                source: "vat".to_string(),
                overridable: true,
            }],
        }];
        state.set_link_projection_fields(HashMap::from([
            (0, vec![(1, "vat".to_string())]),
        ]));
        assert!(state.server_owned_fields.is_empty(), "an overridable copy stays editable");
        state.update_from_response(LoadedFormRecord::from_position_response(HashMap::from([
            ("id".to_string(), "7".to_string()),
            ("customer_id".to_string(), "42".to_string()),
            ("text".to_string(), "50".to_string()),
        ]), 1).with_value_overrides(vec![ValueOverride {
            column: "text".to_string(),
            expected_value: "10".to_string(),
            actual_value: "50".to_string(),
            source: OverrideSource::CopiedLinkedValue as i32,
            ..Default::default()
        }])).unwrap();
        use kompress_app::scripts::OverrideWrite;
        let writes = |state: &FormState| state.override_writes().unwrap();
        let schema = TableStructureResponse { columns: vec![TableColumn {
            name: "text".into(), field_type: "text".into(), cell_kind: CellKind::Text as i32,
            ..Default::default()
        }], ..Default::default() };
        let intent = |state: &FormState| state.convert_save_data(
            &HashMap::from([("text".to_string(), state.values[1].clone())]), &schema,
        ).unwrap().remove("text").unwrap().operation.unwrap();

        assert!(state.value_overrides["text"].is_manual());
        assert!(writes(&state).is_empty(), "a saved override is omitted until edited");
        state.apply_link_projection_hydration(0, 42, &HashMap::from([("vat".into(), "90".into())]));
        assert_eq!(state.value_overrides["text"].expected.as_deref(), Some("10"));

        assert!(crate::pages::forms::scripts::reset_value_override(&mut state, 1));
        assert_eq!(state.field_value(1), "10");
        assert_eq!(writes(&state)["text"], OverrideWrite::Automatic);
        assert!(matches!(intent(&state), Operation::Automatic(_)));
        state.sync_baseline();
        assert!(writes(&state).is_empty());

        state.set_field_value(1, "60".to_string());
        assert!(state.value_overrides["text"].is_manual());
        assert_eq!(writes(&state)["text"], OverrideWrite::Manual("60".into()));
        state.set_field_value(1, "10".to_string());
        assert!(state.value_overrides["text"].is_manual());
        assert!(state.has_unsaved_changes, "a manual choice changes the mode alone");
        assert!(matches!(intent(&state), Operation::Manual(value) if value.kind == Some(Kind::Text("10".into()))));
        state.sync_baseline();
        assert!(crate::pages::forms::scripts::reset_value_override(&mut state, 1));
        assert!(state.has_unsaved_changes);
        assert!(matches!(intent(&state), Operation::Automatic(_)));

        state.set_field_value(1, "60".to_string());
        state.set_field_value(0, "43".to_string());
        let _ = state.begin_link_projection_loads();
        let linked = HashMap::from([("vat".to_string(), "20".to_string())]);
        assert!(state.finish_link_projection_load(0, 43, Some(&linked)));
        assert_eq!(state.field_value(1), "60", "the manual choice survives a link move");
        assert!(state.value_overrides["text"].is_manual());
        assert!(crate::pages::forms::scripts::reset_value_override(&mut state, 1));
        assert_eq!(state.field_value(1), "20");
        assert_eq!(writes(&state)["text"], OverrideWrite::Automatic);
        state.set_field_value(1, String::new());
        assert!(state.value_overrides["text"].is_manual());
        assert!(matches!(intent(&state), Operation::Manual(value) if matches!(value.kind, Some(Kind::Empty(_)))));
        state.sync_baseline();
        assert!(writes(&state).is_empty());
        state.set_field_value(0, "44".to_string());
        let _ = state.begin_link_projection_loads();
        let latest = HashMap::from([("vat".to_string(), "30".to_string())]);
        assert!(state.finish_link_projection_load(0, 44, Some(&latest)));
        assert_eq!(state.field_value(1), "");
        assert!(state.value_overrides["text"].is_manual());
        assert!(crate::pages::forms::scripts::reset_value_override(&mut state, 1));
        assert_eq!(state.field_value(1), "30");
        assert_eq!(writes(&state)["text"], OverrideWrite::Automatic);
        state.reset_to_empty();
        assert_eq!(writes(&state)["text"], OverrideWrite::Automatic);
        assert!(matches!(intent(&state), Operation::Automatic(_)));
    }

    #[test]
    fn exchange_rate_fields_only_send_manual_edits_and_resets() {
        use common::proto::kompress::common::{CellKind, cell_value::Kind, cell_write::Operation};
        use common::proto::kompress::table_structure::{CompanionRole, TableColumn, TableStructureResponse};
        use common::proto::kompress::tables_data::{OverrideSource, ValueOverride};
        use crate::pages::forms::scripts::reset_value_override;

        let mut state = FormState::new("sales".into(), "invoice".into(), vec![
            semantic_field("date"), semantic_field("numeric"),
        ]);
        let schema = TableStructureResponse { columns: vec![
            TableColumn {
                name: "date".into(), field_type: "date".into(), cell_kind: CellKind::Temporal as i32,
                generated_role: CompanionRole::ExchangeRateDate as i32, ..Default::default()
            },
            TableColumn {
                name: "numeric".into(), field_type: "numeric".into(), cell_kind: CellKind::Decimal as i32,
                generated_role: CompanionRole::ExchangeRate as i32, ..Default::default()
            },
        ] };
        state.column_info = kompress_app::field_info::build_table_column_info("invoice", &schema, &[], &[], &[])
            .unwrap().into_iter().map(|info| (info.name.clone(), info)).collect();
        let writes = |form: &FormState| form.convert_save_data(&form.canonical_row_data().unwrap(), &schema).unwrap();

        assert!(writes(&state).is_empty());
        state.set_field_value(0, "2026-10-30".into());
        let mut insert = writes(&state);
        assert!(matches!(insert.remove("date").unwrap().operation,
            Some(Operation::Manual(value)) if value.kind == Some(Kind::Temporal("2026-10-30".into()))));
        assert!(insert.is_empty());
        assert!(reset_value_override(&mut state, 0));
        assert!(writes(&state).is_empty());

        state.update_from_response(LoadedFormRecord::from_position_response(HashMap::from([
            ("id".into(), "1".into()), ("date".into(), "2026-10-30".into()), ("numeric".into(), "1.25".into()),
        ]), 1).with_value_overrides(vec![ValueOverride {
            column: "date".into(), source: OverrideSource::ExchangeRate as i32,
            expected_value: "2026-10-29".into(), ..Default::default()
        }])).unwrap();
        assert!(writes(&state).is_empty());
        state.set_field_value(1, "1.3".into());
        assert!(matches!(writes(&state).remove("numeric").unwrap().operation,
            Some(Operation::Manual(value)) if value.kind == Some(Kind::Decimal("1.3".into()))));
        assert!(reset_value_override(&mut state, 1));
        assert_eq!(state.field_value(1), "1.25");
        assert!(writes(&state).is_empty());
        assert!(reset_value_override(&mut state, 0));
        assert!(matches!(writes(&state)["date"].operation, Some(Operation::Automatic(_))));
    }

    #[test]
    fn deliberate_new_row_inputs_are_manual_and_clear_restores_automatic() {
        use kompress_app::scripts::{CopiedColumn, LinkedValueSource, OverrideWrite};
        let mut state = FormState::new("sales".into(), "items".into(), vec![semantic_field("text")]);
        state.linked_value_sources = vec![LinkedValueSource {
            link_column: "card".into(), target_table: "cards".into(),
            columns: vec![CopiedColumn { output: "text".into(), source: "batch".into(), overridable: true }],
        }];
        let write = |state: &FormState| state.override_writes().unwrap().remove("text").unwrap();
        state.begin_new_row();
        assert_eq!(write(&state), OverrideWrite::Automatic);
        state.apply_carry_transfer(
            &BTreeMap::from([("text".into(), CarryRuleKind::Copy.rule("batch"))]),
            &HashMap::from([("batch".into(), "B1".into())]),
        ).unwrap();
        assert_eq!(write(&state), OverrideWrite::Manual("B1".into()));
        state.apply_carry_transfer(&BTreeMap::from([("text".into(), CarryRule::Clear)]), &HashMap::new()).unwrap();
        assert_eq!(write(&state), OverrideWrite::Automatic);
        state.active_filter = Some(FormFilter {
            linked: Vec::new(), children: Vec::new(), child_reference_profile: None,
            free_query: String::new(), constraints: Vec::new(), order: None,
            locked_values: HashMap::from([("text".into(), "B2".into())]),
        });
        state.begin_new_row();
        assert_eq!(write(&state), OverrideWrite::Manual("B2".into()));
    }

    #[test]
    fn background_child_counts_reject_stale_results_and_handle_failures() {
        let mut field = semantic_field("text");
        field.original_display_name = "Child rows".to_string();
        field.display_name = "Child rows [ch]".to_string();
        field.data_key = "Child rows".to_string();
        field.field_type = common::field_type::FieldType::ChildReference;
        field.is_computed = true;
        let mut state = FormState::new(
            "profile".to_string(), "parent".to_string(), vec![field],
        );
        state.set_child_references(vec![super::ChildReferenceField {
            field_index: 0,
            child_table: "children".to_string(),
            foreign_key: "parent".to_string(),
        }]);
        state.id = 7;
        state.queue_child_reference_counts();
        let old = state.child_count_request.clone().unwrap();
        assert!(state.child_counts_pending);
        assert_eq!(state.field_value(0), "…");

        state.queue_child_reference_counts();
        let current = state.child_count_request.clone().unwrap();
        assert!(!state.apply_child_reference_counts(&old, 7, vec![(0, Ok(99))]));
        assert!(!state.apply_child_reference_counts(&current, 8, vec![(0, Ok(99))]));
        assert_eq!(state.field_value(0), "…");
        assert!(state.apply_child_reference_counts(&current, 7, vec![(0, Ok(3))]));
        assert_eq!(state.field_value(0), "3");
        assert!(!state.has_unsaved_changes);

        state.queue_child_reference_counts();
        let request = state.child_count_request.clone().unwrap();
        assert!(state.apply_child_reference_counts(&request, 7, vec![(0, Err("offline".into()))]));
        assert_eq!(state.field_value(0), "?");
        assert_eq!(state.id, 7);

        state.queue_child_reference_counts();
        let request = state.child_count_request.clone().unwrap();
        state.update_from_response(LoadedFormRecord::from_position_response(
            HashMap::from([("id".to_string(), "7".to_string()), ("Child rows".to_string(), "25".to_string())]), 1,
        )).unwrap();
        assert_eq!(state.field_value(0), "");
        assert!(!state.stored_row_data.contains_key("Child rows"));
        assert!(!state.script_row_data().unwrap().contains_key("Child rows"));
        assert!(state.canonical_row_data().unwrap().is_empty());
        assert!(!state.apply_child_reference_counts(&request, 7, vec![(0, Ok(99))]));

        state.queue_child_reference_counts();
        let request = state.child_count_request.clone().unwrap();
        state.reset_to_empty();
        state.id = 7;
        assert!(!state.apply_child_reference_counts(&request, 7, vec![(0, Ok(99))]));

        state.reset_to_empty();
        state.queue_child_reference_counts();
        assert!(!state.child_counts_pending);
        assert!(state.child_count_request.is_none());
        assert_eq!(state.field_value(0), "empty");
    }

    #[test]
    fn an_already_named_link_is_not_looked_up_again() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer_id".to_string(),
                field_type: common::field_type::FieldType::BigInt,
                is_link: true,
                is_computed: false,
                link_target_table: Some("customer".to_string()),
            }],
        );

        state.set_field_value(0, "42".to_string());
        assert_eq!(state.pending_link_hydrations().len(), 1);

        state.apply_link_hydration(0, &["Acme".to_string()], 42);
        assert!(state.pending_link_hydrations().is_empty());
    }

    #[test]
    fn an_empty_link_field_has_nothing_to_look_up() {
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![FieldDefinition {
                original_display_name: "customer".to_string(),
                display_name: "customer".to_string(),
                data_key: "customer_id".to_string(),
                field_type: common::field_type::FieldType::BigInt,
                is_link: true,
                is_computed: false,
                link_target_table: Some("customer".to_string()),
            }],
        );

        assert!(state.pending_link_hydrations().is_empty());

        state.set_field_value(0, "not a row id".to_string());
        assert!(state.pending_link_hydrations().is_empty());
    }

    #[test]
    fn relationship_filter_prefills_and_locks_its_foreign_key() {
        let mut state = FormState::new(
            "profile".to_string(),
            "items".to_string(),
            vec![FieldDefinition {
                original_display_name: "orders".to_string(),
                display_name: "orders".to_string(),
                data_key: "orders_id".to_string(),
                field_type: common::field_type::FieldType::BigInt,
                is_link: true,
                is_computed: false,
                link_target_table: Some("orders".to_string()),
            }],
        );
        state.active_filter = Some(FormFilter {
            linked: Vec::new(),
            children: Vec::new(),
            child_reference_profile: None,
            free_query: String::new(),
            constraints: vec![ColumnConstraint {
                column: "orders_id".to_string(),
                query: "42".to_string(),
                mode: MatchMode::Exact as i32,
            }],
            order: None,
            locked_values: HashMap::from([("orders_id".to_string(), "42".to_string())]),
        });

        state.apply_filter_locked_values();
        assert_eq!(state.field_value(0), "42");
        assert!(state.has_unsaved_changes());
        assert!(!state.supports_suggestions(0));

        state.set_field_value(0, "99".to_string());
        assert_eq!(state.field_value(0), "42");
    }

    fn new_row_fixture() -> FormState {
        let mut state = FormState::new(
            "profile".to_string(),
            "items".to_string(),
            ["orders_id", "name", "stock"]
                .into_iter()
                .map(|name| FieldDefinition {
                    original_display_name: name.to_string(),
                    display_name: name.to_string(),
                    data_key: name.to_string(),
                    field_type: common::field_type::FieldType::Text,
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                })
                .collect(),
        );
        state.set_quantity_ledger_fields(vec![2]);
        state
    }

    #[test]
    fn begin_new_row_restores_filter_locked_values_as_unsaved() {
        let mut state = new_row_fixture();
        state.active_filter = Some(FormFilter {
            linked: Vec::new(),
            children: Vec::new(),
            child_reference_profile: None,
            free_query: String::new(),
            constraints: Vec::new(),
            order: None,
            locked_values: HashMap::from([("orders_id".to_string(), "42".to_string())]),
        });
        state.set_field_value(1, "Widget".to_string());
        state.total_count = 7;
        state.current_position = 3;

        state.begin_new_row();

        assert_eq!(state.field_value(0), "42");
        assert_eq!(state.field_value(1), "");
        assert!(state.has_unsaved_changes());
        assert_eq!(state.total_count, 7);
        assert_eq!(state.current_position, 8);
    }

    #[test]
    fn begin_new_row_keeps_the_defaults_reset_to_empty_installs() {
        let mut state = new_row_fixture();
        state.set_field_value(1, "Widget".to_string());

        state.begin_new_row();

        assert_eq!(state.field_value(2), "0");
    }

    #[test]
    fn begin_new_row_marks_the_new_entry_slot_as_loaded() {
        for total_count in [0, 3, 12] {
            let mut state = new_row_fixture();
            state.id = total_count as i64;
            state.total_count = total_count;
            state.current_position = total_count.max(1);
            state.loaded_position = state.current_position;

            state.begin_new_row();

            assert_eq!(state.current_position, total_count + 1);
            assert_eq!(state.loaded_position, state.current_position);
            if total_count > 0 {
                state.current_position -= 1;
                assert_ne!(state.current_position, state.loaded_position);
            }
        }
    }

    #[test]
    fn begin_new_row_without_a_filter_leaves_a_clean_empty_row() {
        let mut state = new_row_fixture();
        state.id = 12;
        state.set_field_value(1, "Widget".to_string());

        state.begin_new_row();

        assert_eq!(state.id, 0);
        assert_eq!(state.field_value(0), "");
        assert_eq!(state.field_value(1), "");
        assert!(!state.has_unsaved_changes());
    }

    fn invoice_lines_fixture() -> FormState {
        let mut state = FormState::new(
            "sales".to_string(),
            "invoice_lines".to_string(),
            vec![
                named_semantic_field("document_number", "text"),
                named_semantic_field("line_number", "text"),
                named_semantic_field("issue_date", "date"),
                named_semantic_field("item_code", "text"),
            ],
        );
        state.carry_rules.defaults = vec![CarryTransfer {
            destination: CarryDestination::This,
            fields: [
                ("document_number", CarryRuleKind::Copy),
                ("line_number", CarryRuleKind::Increment),
                ("issue_date", CarryRuleKind::Today),
            ]
            .into_iter()
            .map(|(key, kind)| (key.to_string(), kind.rule(key)))
            .collect(),
        }];
        // A saved row: the one a new row carries from.
        state.id = 44;
        state
    }

    fn today_compact() -> String {
        jiff::ZonedDateTime::now().date().strftime("%Y%m%d").to_string()
    }

    #[test]
    fn a_new_row_copies_increments_and_dates_the_fields_it_was_told_to() {
        let mut state = invoice_lines_fixture();
        state.set_field_value(0, "INV-2026-0044".to_string());
        state.set_field_value(1, "009".to_string());
        state.set_field_value(3, "SKU-1".to_string());

        state.begin_new_row();

        assert_eq!(state.field_value(0), "INV-2026-0044");
        assert_eq!(state.field_value(1), "010");
        assert_eq!(state.field_value(2), today_compact());
        // No rule, so the field is left the way a new row found it.
        assert_eq!(state.field_value(3), "");
        assert!(state.has_unsaved_changes());
    }

    #[test]
    fn a_field_with_nothing_to_carry_from_stays_empty() {
        let mut state = invoice_lines_fixture();
        state.carry_rules.defaults[0].fields.remove("issue_date");

        state.begin_new_row();

        assert_eq!(state.field_value(0), "");
        assert_eq!(state.field_value(1), "");
        assert!(!state.has_unsaved_changes());
    }

    #[test]
    fn increment_leaves_a_value_it_cannot_raise() {
        let mut state = invoice_lines_fixture();
        state.carry_rules.defaults[0].fields.remove("issue_date");
        state.set_field_value(1, "draft".to_string());

        state.begin_new_row();

        assert_eq!(state.field_value(1), "");
    }

    #[test]
    fn today_leaves_a_datetime_field_alone() {
        let mut state = FormState::new(
            "sales".to_string(),
            "invoice_lines".to_string(),
            vec![named_semantic_field("created_at", "raw_datetime")],
        );
        state.carry_rules.defaults = vec![CarryTransfer {
            destination: CarryDestination::This,
            fields: BTreeMap::from([("created_at".to_string(), CarryRule::Today)]),
        }];
        state.id = 44;

        state.begin_new_row();

        assert_eq!(state.field_value(0), "");
    }

    #[test]
    fn clearing_a_new_row_and_starting_it_again_carries_the_same_values() {
        let mut state = invoice_lines_fixture();
        state.set_field_value(0, "INV-2026-0044".to_string());
        state.set_field_value(1, "009".to_string());

        state.begin_new_row();
        // What reverting a new entry does.
        state.begin_new_row();

        assert_eq!(state.field_value(0), "INV-2026-0044");
        assert_eq!(state.field_value(1), "010");
    }

    #[test]
    fn sticky_hands_back_the_last_value_the_user_entered() {
        let mut state = invoice_lines_fixture();
        state.carry_rules.defaults[0].fields.insert("item_code".to_string(), CarryRule::Sticky);
        // Typed on one row, then a different row is loaded over it.
        state.set_field_value(3, "SKU-8841".to_string());
        state
            .update_from_response(LoadedFormRecord::from_position_response(
                HashMap::from([("item_code".to_string(), "SKU-2".to_string())]),
                1,
            ))
            .expect("row loads");

        state.begin_new_row();

        assert_eq!(state.field_value(3), "SKU-8841");
    }

    #[test]
    fn a_rule_never_overwrites_a_filter_locked_field() {
        let mut state = invoice_lines_fixture();
        state.active_filter = Some(FormFilter {
            linked: Vec::new(),
            children: Vec::new(),
            child_reference_profile: None,
            free_query: String::new(),
            constraints: Vec::new(),
            order: None,
            locked_values: HashMap::from([(
                "document_number".to_string(),
                "INV-2026-0100".to_string(),
            )]),
        });
        state.values[0] = "INV-2026-0044".to_string();

        state.begin_new_row();

        assert_eq!(state.field_value(0), "INV-2026-0100");
    }

    #[test]
    fn a_rule_never_writes_a_computed_field() {
        let mut state = invoice_lines_fixture();
        state.fields[0].is_computed = true;
        state.values[0] = "INV-2026-0044".to_string();

        state.begin_new_row();

        assert_eq!(state.field_value(0), "");
    }

    #[test]
    fn child_carry_overrides_row_carry_and_is_unsaved() {
        let mut state = invoice_lines_fixture();
        state.values[0] = "Previous child".to_string();
        state.begin_new_row();
        state.apply_carry_transfer(
            &BTreeMap::from([("document_number".to_string(), CarryRuleKind::Copy.rule("Parent Number"))]),
            &HashMap::from([("Parent Number".to_string(), "Parent document".to_string())]),
        ).unwrap();
        assert_eq!(state.field_value(0), "Parent document");
        assert!(state.has_unsaved_changes());
    }

    #[test]
    fn child_carry_formats_dates_and_leaves_existing_rows_alone() {
        let mut state = invoice_lines_fixture();
        state.begin_new_row();
        let rules = BTreeMap::from([("issue_date".to_string(), CarryRuleKind::Copy.rule("date"))]);
        let values = HashMap::from([("date".to_string(), "2026-09-05".to_string())]);
        state.apply_carry_transfer(&rules, &values).unwrap();
        assert_eq!(state.canonical_server_value(2, &state.values[2]).unwrap(), "2026-09-05");
        state.id = 42;
        let before = state.values.clone();
        assert!(state.apply_carry_transfer(&rules, &values).is_err());
        assert_eq!(state.values, before);
    }

    #[test]
    fn child_carry_validates_all_targets_before_writing() {
        let mut state = invoice_lines_fixture();
        state.begin_new_row();
        let before = state.values.clone();
        let rules = BTreeMap::from([("document_number".to_string(), CarryRuleKind::Copy.rule("number"))]);
        let sources = HashMap::from([("number".to_string(), "Parent document".to_string())]);
        let mut invalid = rules.clone();
        invalid.insert("missing".to_string(), CarryRule::Clear);
        assert!(state.apply_carry_transfer(&invalid, &sources).is_err());
        assert_eq!(state.values, before);
        state.fields[0].is_computed = true;
        assert!(state.apply_carry_transfer(&rules, &sources).is_err());
        assert_eq!(state.values, before);
    }

    #[test]
    fn child_carry_cannot_overwrite_the_parent_filter() {
        let mut state = invoice_lines_fixture();
        state.active_filter = Some(FormFilter {
            linked: Vec::new(),
            children: Vec::new(),
            child_reference_profile: None,
            free_query: String::new(),
            constraints: Vec::new(),
            order: None,
            locked_values: HashMap::from([("document_number".to_string(), "Parent A".to_string())]),
        });
        state.begin_new_row();
        assert!(state.apply_carry_transfer(
            &BTreeMap::from([("document_number".to_string(), CarryRuleKind::Copy.rule("number"))]),
            &HashMap::from([("number".to_string(), "Parent B".to_string())]),
        ).is_err());
        assert_eq!(state.field_value(0), "Parent A");
    }

    fn info_field(key: &str, is_link: bool) -> FieldDefinition {
        FieldDefinition {
            original_display_name: key.to_string(),
            display_name: key.to_string(),
            data_key: key.to_string(),
            field_type: if is_link {
                common::field_type::FieldType::BigInt
            } else {
                common::field_type::FieldType::Text
            },
            is_link,
            is_computed: false,
            link_target_table: is_link.then(|| "customers".to_string()),
        }
    }

    fn plain_column_info(name: &str) -> kompress_app::field_info::ColumnInfo {
        use kompress_app::field_info::{ColumnInfo, FieldEditability, FieldOriginKind};
        ColumnInfo {
            name: name.to_string(),
            declared_type: common::field_type::FieldType::Text,
            storage_type: Some("text".to_string()),
            origin: FieldOriginKind::Plain,
            filter_category: FieldOriginKind::Plain.filter_category(),
            editability: FieldEditability::Editable,
            link_target: None,
            link_mode: None,
            link_display_script: None,
            coupled_linked_columns: Vec::new(),
            linked_value: None,
            script: None,
            used_by: Vec::new(),
            child_reference: None,
            unique: false,
            rounded: false,
            quantity_ledger: false,
            boolean_ledger: None,
            ledger_sources: Vec::new(),
            ledger_targets: Vec::new(),
            fixed_currency: None,
            related_columns: Vec::new(),
            validation: None,
            carry: None,
        }
    }

    fn with_info(state: &mut FormState, info: kompress_app::field_info::ColumnInfo) {
        state.column_info.insert(info.name.clone(), info);
    }

    fn row(key: &str, value: &str) -> (String, String) {
        (key.to_string(), value.to_string())
    }

    #[test]
    fn data_menu_shows_a_script_with_live_inputs_and_its_override() {
        use common::script_operations::{AggregateOperation, LedgerEffectOperation};
        use kompress_app::field_info::{
            ColumnScriptInfo, FieldEditability, FieldOriginKind, ScriptInputKind,
        };
        let mut state = FormState::new(
            "profile".to_string(),
            "orders".to_string(),
            vec![
                info_field("price", false),
                info_field("quantity", false),
                info_field("total", false),
                info_field("customer", true),
            ],
        );
        state.values[0] = "12".to_string();
        state.baseline_values[0] = "10".to_string();
        state.values[1] = "2".to_string();
        state.baseline_values[1] = "2".to_string();
        state.values[2] = "30".to_string();
        state.link_display_map.insert(3, "Acme".to_string());
        state.value_overrides.insert(
            "total".to_string(),
            crate::pages::forms::scripts::FormOverride {
                expected: Some("24".to_string()),
                mode: crate::pages::forms::scripts::OverrideMode::Manual,
                ..Default::default()
            },
        );
        let mut price = plain_column_info("price");
        price.used_by = vec!["total".to_string()];
        with_info(&mut state, price);
        let mut total = plain_column_info("total");
        total.origin = FieldOriginKind::ScriptOverridable;
        total.editability = FieldEditability::AutoEditable;
        total.script = Some(ColumnScriptInfo {
            id: 1,
            script: "(* price quantity)".to_string(),
            readable_formula: "price × quantity".to_string(),
            formula_preview: "price × quantity".to_string(),
            description: "Line total".to_string(),
            client_evaluable: true,
            overridable: true,
            inputs: vec![
                ScriptInputKind::ThisRow {
                    column: "price".to_string(),
                    source_script: None,
                    source_ledger: Vec::new(),
                },
                ScriptInputKind::ThisRow {
                    column: "quantity".to_string(),
                    source_script: None,
                    source_ledger: Vec::new(),
                },
                ScriptInputKind::LinkedColumn {
                    link_column: "customer".to_string(),
                    target_table: "customers".to_string(),
                    column: "discount".to_string(),
                    source_script: None,
                    source_ledger: Vec::new(),
                },
                ScriptInputKind::RelatedAggregate {
                    operation: AggregateOperation::Sum,
                    via_table: "order_lines".to_string(),
                    column: Some("amount".to_string()),
                },
                ScriptInputKind::QuantityEffect {
                    operation: LedgerEffectOperation::Add,
                    target_table: "stock".to_string(),
                    column: "qty".to_string(),
                },
            ],
        });
        with_info(&mut state, total);

        let (_, rows) = state.semantic_data_menu(2).expect("script data menu");
        assert_eq!(&rows[1..], &[
            row("Origin", "Auto (editable)"),
            row("Editability", "Editable (auto)"),
            row("Description", "Line total"),
            row("Formula", "price × quantity"),
            row("Input", "price = 12 (modified)"),
            row("Input", "quantity = 2"),
            row("Input", "customers.discount via customer = Acme"),
            row("Input", "sum(order_lines.amount)"),
            row("Input", "add(stock.qty)"),
            row("Calculated", "24"),
            row("Current", "30"),
        ]);

        let (_, rows) = state.semantic_data_menu(0).expect("input data menu");
        assert_eq!(&rows[1..], &[row("Used by", "total")]);

        let total = state.column_info.get_mut("total").unwrap();
        total.origin = FieldOriginKind::ScriptStrict;
        total.editability = FieldEditability::ReadOnly;
        state.value_overrides.clear();
        let (_, rows) = state.semantic_data_menu(2).expect("strict script data menu");
        assert!(rows.contains(&row("Origin", "Formula (locked)")));
        assert!(rows.contains(&row("Editability", "Read-only")));
        assert!(!rows.iter().any(|(key, _)| key == "Calculated" || key == "Current"));

        state.column_info.get_mut("total").unwrap().script.as_mut().unwrap().client_evaluable = false;
        let (_, rows) = state.semantic_data_menu(2).expect("server script data menu");
        assert!(rows.contains(&row("Origin", "Formula (server)")));

        state.column_info.get_mut("total").unwrap().script.as_mut().unwrap().formula_preview =
            String::new();
        let (_, rows) = state.semantic_data_menu(2).expect("long script data menu");
        assert!(!rows.iter().any(|(key, _)| key == "Formula"));
        assert!(rows.contains(&row("Input", "quantity = 2")));
    }

    #[test]
    fn data_menu_lists_the_values_a_copied_link_also_fills() {
        use kompress_app::field_info::{ColumnLinkMode, FieldOriginKind};
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![info_field("customer", true)],
        );
        state.link_modes.insert("customer".to_string(), LinkMode::Copied);
        let mut customer = plain_column_info("customer");
        customer.origin = FieldOriginKind::LinkCopied;
        customer.link_target = Some("customers".to_string());
        customer.link_mode = Some(ColumnLinkMode::Copied);
        customer.coupled_linked_columns = vec!["customer_name".to_string(), "vat".to_string()];
        with_info(&mut state, customer);

        let (_, rows) = state.semantic_data_menu(0).expect("link data menu");

        assert_eq!(rows, vec![
            row("Type", "bigint"),
            row("Link mode", "COPIED"),
            row("Origin", "Copied → customers"),
            row("Also fills", "customer_name, vat"),
        ]);
    }

    #[test]
    fn data_menu_shows_where_a_linked_value_comes_from() {
        use kompress_app::field_info::{ColumnLinkMode, FieldOriginKind, LinkedValueSource};
        use common::proto::kompress::tables_data::{ResolvedTableLink, ResolvedTableLinkStatus};
        let mut state = FormState::new(
            "profile".to_string(),
            "invoice".to_string(),
            vec![info_field("customer_name", false)],
        );
        state.resolved_links.insert("customer".to_string(), ResolvedTableLink {
            id: 7,
            status: ResolvedTableLinkStatus::Superseded as i32,
            ..Default::default()
        });
        let mut name = plain_column_info("customer_name");
        name.origin = FieldOriginKind::LinkedValue;
        name.linked_value = Some(LinkedValueSource {
            link_column: "customer".to_string(),
            source_column: "name".to_string(),
            source_table: Some("customers".to_string()),
            mode: Some(ColumnLinkMode::Copied),
            overridable: false,
            source_script: None,
        });
        with_info(&mut state, name);

        let (_, rows) = state.semantic_data_menu(0).expect("copied linked value data menu");
        assert_eq!(&rows[1..], &[
            row("Origin", "From customer → name (Copied)"),
            row("Source", "customer → customers.name"),
            row("Mode", "Copied"),
            row("Status", "Source changed"),
        ]);

        let source = state.column_info.get_mut("customer_name").unwrap().linked_value.as_mut().unwrap();
        source.mode = Some(ColumnLinkMode::Lookup);
        let (_, rows) = state.semantic_data_menu(0).expect("lookup linked value data menu");
        assert_eq!(&rows[1..], &[
            row("Origin", "From customer → name (Lookup)"),
            row("Source", "customer → customers.name"),
            row("Mode", "Lookup"),
        ]);

        // A display column without its own mode reads the way its link does.
        state.column_info.get_mut("customer_name").unwrap().linked_value.as_mut().unwrap().mode = None;
        let mut customer = plain_column_info("customer");
        customer.link_mode = Some(ColumnLinkMode::Copied);
        with_info(&mut state, customer);
        let (_, rows) = state.semantic_data_menu(0).expect("display column data menu");
        assert!(rows.contains(&row("Mode", "Copied")));
        assert!(rows.contains(&row("Status", "Source changed")));
    }

    #[test]
    fn data_menu_lists_validation_rules_carry_rule_and_flags() {
        use kompress_app::field_info::{ColumnCarryRule, ColumnValidationRules, FieldEditability};
        let mut state = FormState::new(
            "profile".to_string(),
            "items".to_string(),
            vec![info_field("code", false)],
        );
        let mut code = plain_column_info("code");
        code.editability = FieldEditability::Locked;
        code.unique = true;
        code.rounded = true;
        code.validation = Some(ColumnValidationRules {
            required: true,
            required_by: vec!["kind".to_string()],
            locked: true,
            min_length: Some(2),
            max_length: Some(8),
            has_pattern: true,
            pattern_description: Some("Letters".to_string()),
            allowed_values: vec!["AB".to_string(), "CD".to_string()],
            mask_pattern: Some("AA-00".to_string()),
            external_validation: true,
        });
        code.carry = Some(ColumnCarryRule::Increment { source_column: None });
        with_info(&mut state, code);

        let (_, rows) = state.semantic_data_menu(0).expect("validated data menu");
        assert_eq!(&rows[1..], &[
            row("Editability", "Locked"),
            row("Unique", "Yes"),
            row("Rounded", "Yes"),
            row(
                "Rules",
                "Required, Required by kind, Length 2–8, Pattern: Letters, One of AB | CD, Mask AA-00, External validation",
            ),
            row("New row", "Increment"),
        ]);

        state.column_info.get_mut("code").unwrap().carry = Some(ColumnCarryRule::Copy {
            source_column: Some("previous_code".to_string()),
        });
        let (_, rows) = state.semantic_data_menu(0).expect("copy carry data menu");
        assert_eq!(rows.last(), Some(&row("New row", "Copy from previous_code")));
    }
}
