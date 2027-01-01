mod tests {
    use common::field_type::FieldType;
    use super::*;
    use crate::pages::forms::FieldDefinition;

    fn make_field(name: &str, field_type: FieldType, is_link: bool) -> FieldDefinition {
        FieldDefinition {
            original_display_name: name.to_string(),
            display_name: name.to_string(),
            data_key: name.to_string(),
            field_type,
            is_link,
            is_computed: false,
            link_target_table: None,
        }
    }

    fn aggregate_dependency_cache(
        operation: AggregateOperation,
        value: &str,
        field_type: Option<FieldType>,
        currency: Option<&str>,
    ) -> ScriptDependencyCache {
        ScriptDependencyCache {
            aggregate_values: HashMap::from([(
                (
                    operation,
                    "items".to_string(),
                    "price".to_string(),
                    "invoice".to_string(),
                ),
                HydratedScriptValue {
                    value: common::cell_input::convert_input_value(value, match operation {
                        AggregateOperation::Exists | AggregateOperation::Any | AggregateOperation::All => common::proto::kompress::common::CellKind::Boolean,
                        AggregateOperation::Count | AggregateOperation::CountDistinct | AggregateOperation::CountRows => common::proto::kompress::common::CellKind::Integer,
                        _ if currency.is_some() => common::proto::kompress::common::CellKind::Money,
                        _ => common::proto::kompress::common::CellKind::Decimal,
                    }, field_type.as_ref().unwrap_or(&FieldType::Numeric), currency.unwrap_or("")).unwrap(),
                    field_type,
                },
            )]),
            ..ScriptDependencyCache::default()
        }
    }

    #[test]
    fn recomputes_simple_same_table_script() {
        let mut form = FormState::new(
            "finance".to_string(),
            "invoice".to_string(),
            vec![
                make_field("left", FieldType::Numeric, false),
                make_field("right", FieldType::Numeric, false),
                make_field("total", FieldType::Numeric, false),
            ],
        );
        form.values = vec!["1".to_string(), "2".to_string(), String::new()];
        form.table_column_types.insert(
            "invoice".to_string(),
            HashMap::from([
                ("left".to_string(), FieldType::Numeric),
                ("right".to_string(), FieldType::Numeric),
                ("total".to_string(), FieldType::Numeric),
            ]),
        );
        form.set_table_scripts(vec![FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "total".to_string(),
            target_column_type: FieldType::Numeric,
            script:
                r#"(decimal-add (steel_get_column "invoice" "left") (steel_get_column "invoice" "right"))"#
                    .to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![
                FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: String::new(),
                    name_in_script: "invoice".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "left".to_string(),
                    },
                },
                FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: String::new(),
                    name_in_script: "invoice".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "right".to_string(),
                    },
                },
            ],
            client_evaluable: true,
        }]);

        recompute_script_fields(&mut form, true).expect("script should recompute");

        assert_eq!(form.values[2], "3");
        assert!(form.fields[2].is_computed);
    }

    #[test]
    fn recomputes_cross_table_script_from_cached_row() {
        let mut form = FormState::new(
            "finance".to_string(),
            "invoice".to_string(),
            vec![
                make_field("department", FieldType::BigInt, true),
                make_field("amount", FieldType::Numeric, false),
                make_field("total", FieldType::Numeric, false),
            ],
        );
        form.values = vec!["7".to_string(), "5".to_string(), String::new()];
        form.table_column_types.insert(
            "invoice".to_string(),
            HashMap::from([
                ("department".to_string(), FieldType::BigInt),
                ("amount".to_string(), FieldType::Numeric),
                ("total".to_string(), FieldType::Numeric),
            ]),
        );
        form.table_column_types.insert(
            "department".to_string(),
            HashMap::from([("bonus".to_string(), FieldType::Numeric)]),
        );
        form.script_dependency_cache.column_values.insert(
            ("department".to_string(), 7, "bonus".to_string()),
            HydratedScriptValue {
                value: common::proto::kompress::common::CellValue { kind: Some(common::proto::kompress::common::cell_value::Kind::Decimal("2".into())) },
                field_type: Some(FieldType::Numeric),
            },
        );
        form.set_table_scripts(vec![FormTableScript {
            enforcement: Default::default(),
            id: 2,
            target_column: "total".to_string(),
            target_column_type: FieldType::Numeric,
            script: r#"(decimal-add (steel_get_column "invoice" "amount") (steel_get_column "department" "bonus"))"#
                .to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![
                FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: String::new(),
                    name_in_script: "invoice".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "amount".to_string(),
                    },
                },
                FormScriptDependency {
                    target_table: "department".to_string(),
                    link_column: "department".to_string(),
                    name_in_script: "department".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "bonus".to_string(),
                    },
                },
            ],
            client_evaluable: true,
        }]);

        recompute_script_fields(&mut form, true).expect("script should recompute");

        assert_eq!(form.values[2], "7");
    }

    /// An invoice names the same table twice, as `odberatel` and `dodavatel`.
    /// Each name a script writes has to read the row its own link points at,
    /// which no transformation of the table name could tell apart.
    #[test]
    fn two_links_to_one_table_read_different_rows() {
        let mut form = FormState::new(
            "finance".to_string(),
            "faktura".to_string(),
            vec![
                make_field("odberatel", FieldType::BigInt, true),
                make_field("dodavatel", FieldType::BigInt, true),
                make_field("total", FieldType::Numeric, false),
            ],
        );
        form.values = vec!["7".to_string(), "9".to_string(), String::new()];
        form.table_column_types.insert(
            "faktura".to_string(),
            HashMap::from([
                ("odberatel".to_string(), FieldType::BigInt),
                ("dodavatel".to_string(), FieldType::BigInt),
                ("total".to_string(), FieldType::Numeric),
            ]),
        );
        form.table_column_types.insert(
            "adresar".to_string(),
            HashMap::from([("zlava".to_string(), FieldType::Numeric)]),
        );
        for (row_id, value) in [(7, "2"), (9, "40")] {
            form.script_dependency_cache.column_values.insert(
                ("adresar".to_string(), row_id, "zlava".to_string()),
                HydratedScriptValue {
                    value: common::proto::kompress::common::CellValue { kind: Some(common::proto::kompress::common::cell_value::Kind::Decimal(value.into())) },
                    field_type: Some(FieldType::Numeric),
                },
            );
        }
        form.set_table_scripts(vec![FormTableScript {
            enforcement: Default::default(),
            id: 3,
            target_column: "total".to_string(),
            target_column_type: FieldType::Numeric,
            script: r#"(decimal-add (steel_get_column "odberatel" "zlava") (steel_get_column "dodavatel" "zlava"))"#
                .to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![
                FormScriptDependency {
                    target_table: "adresar".to_string(),
                    link_column: "odberatel".to_string(),
                    name_in_script: "odberatel".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "zlava".to_string(),
                    },
                },
                FormScriptDependency {
                    target_table: "adresar".to_string(),
                    link_column: "dodavatel".to_string(),
                    name_in_script: "dodavatel".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "zlava".to_string(),
                    },
                },
            ],
            client_evaluable: true,
        }]);

        recompute_script_fields(&mut form, true).expect("script should recompute");

        assert_eq!(
            form.values[2], "42",
            "each link must read the row its own column points at"
        );
    }

    #[test]
    fn prepared_context_exposes_only_declared_columns() {
        let script = FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "total".to_string(),
            target_column_type: FieldType::Text,
            script: r#"(steel_get_column "invoice" "secret")"#.to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "invoice".to_string(),
                link_column: String::new(),
                name_in_script: "invoice".to_string(),
                kind: FormScriptDependencyKind::ColumnAccess {
                    column: "amount".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let row_data = HashMap::from([
            ("amount".to_string(), "10".to_string()),
            ("secret".to_string(), "hidden".to_string()),
        ]);
        let table_column_types = HashMap::from([(
            "invoice".to_string(),
            HashMap::from([
                ("amount".to_string(), FieldType::Numeric),
                ("secret".to_string(), FieldType::Text),
            ]),
        )]);

        let context = prepare_client_script_context(
            &script,
            "invoice",
            &row_data,
            &ScriptDependencyCache::default(),
            &table_column_types,
            &HashMap::new(),
        )
        .expect("declared dependency should prepare");
        let error = crate::steel::execute_client_script_typed(&script.script, "invoice", context)
            .expect_err("undeclared column must not be exposed");

        assert!(error.contains("undeclared column"));
    }

    #[test]
    fn count_over_money_is_a_plain_decimal_value() {
        let script = FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "item_count".to_string(),
            target_column_type: FieldType::Numeric,
            script: r#"(decimal-add @count(items.price via invoice) 1)"#.to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "items".to_string(),
                link_column: "items".to_string(),
                name_in_script: "items".to_string(),
                kind: FormScriptDependencyKind::RelatedAggregate {
                    operation: AggregateOperation::Count,
                    column: Some("price".to_string()),
                    via_table: "invoice".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let dependency_cache = aggregate_dependency_cache(AggregateOperation::Count, "3", Some(FieldType::Money), Some("EUR"));
        let table_column_types = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), FieldType::Money)]),
        )]);
        let table_column_currencies = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), "EUR".to_string())]),
        )]);

        let context = prepare_client_script_context(
            &script,
            "invoice",
            &HashMap::new(),
            &dependency_cache,
            &table_column_types,
            &table_column_currencies,
        )
        .expect("money count should prepare as a plain value");
        let result = crate::steel::execute_client_script_typed(&script.script, "invoice", context)
            .expect("plain count should support decimal arithmetic");

        assert_eq!(result.as_deref(), Some("4"));
    }

    #[test]
    fn empty_money_min_stays_empty_instead_of_becoming_money() {
        let script = FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "minimum".to_string(),
            target_column_type: FieldType::Text,
            script: "@min(items.price via invoice)".to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "items".to_string(),
                link_column: "items".to_string(),
                name_in_script: "items".to_string(),
                kind: FormScriptDependencyKind::RelatedAggregate {
                    operation: AggregateOperation::Min,
                    column: Some("price".to_string()),
                    via_table: "invoice".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let dependency_cache = aggregate_dependency_cache(AggregateOperation::Min, "", Some(FieldType::Money), Some("EUR"));
        let table_column_types = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), FieldType::Money)]),
        )]);
        let table_column_currencies = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), "EUR".to_string())]),
        )]);

        let context = prepare_client_script_context(
            &script,
            "invoice",
            &HashMap::new(),
            &dependency_cache,
            &table_column_types,
            &table_column_currencies,
        )
        .expect("empty money minimum should prepare");
        let result = crate::steel::execute_client_script_typed(&script.script, "invoice", context)
            .expect("empty money minimum should remain a plain empty value");

        assert_eq!(result.as_deref(), Some(""));
    }

    #[test]
    fn money_sum_is_typed_and_checked_against_target_currency() {
        let script = FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "total".to_string(),
            target_column_type: FieldType::Money,
            script: "@sum(items.price via invoice)".to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "items".to_string(),
                link_column: "items".to_string(),
                name_in_script: "items".to_string(),
                kind: FormScriptDependencyKind::RelatedAggregate {
                    operation: AggregateOperation::Sum,
                    column: Some("price".to_string()),
                    via_table: "invoice".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let dependency_cache =
            aggregate_dependency_cache(AggregateOperation::Sum, "12.5", Some(FieldType::Money), Some("EUR"));
        let table_column_types = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), FieldType::Money)]),
        )]);
        let table_column_currencies = HashMap::from([
            (
                "invoice".to_string(),
                HashMap::from([("total".to_string(), "EUR".to_string())]),
            ),
            (
                "items".to_string(),
                HashMap::from([("price".to_string(), "EUR".to_string())]),
            ),
        ]);

        let context = prepare_client_script_context(
            &script,
            "invoice",
            &HashMap::new(),
            &dependency_cache,
            &table_column_types,
            &table_column_currencies,
        )
        .expect("money sum should prepare as money");
        let result = crate::steel::execute_client_script_typed(&script.script, "invoice", context)
            .expect("matching money aggregate should satisfy money target");

        assert_eq!(result.as_deref(), Some("12.50"));
    }

    #[test]
    fn bigint_same_table_dependency_is_rejected_before_execution() {
        let script = FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "copy".to_string(),
            target_column_type: FieldType::Text,
            script: "@id".to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "invoice".to_string(),
                link_column: String::new(),
                name_in_script: "invoice".to_string(),
                kind: FormScriptDependencyKind::ColumnAccess {
                    column: "id".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let row_data =
            HashMap::from([("id".to_string(), "7".to_string())]);
        let table_column_types = HashMap::from([(
            "invoice".to_string(),
            HashMap::from([("id".to_string(), FieldType::BigInt)]),
        )]);

        let error = prepare_client_script_context(
            &script,
            "invoice",
            &row_data,
            &ScriptDependencyCache::default(),
            &table_column_types,
            &HashMap::new(),
        )
        .expect_err("prohibited type must not enter the Steel context");

        assert!(error.contains("prohibited type"));
    }

    #[test]
    fn unknown_dependency_type_is_rejected() {
        let script = FormTableScript::try_from(StoredTableScript {
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "text".to_string(),
            script: "\"value\"".to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![PbScriptDependency {
                target_table: "invoice".to_string(),
                link_column: "invoice".to_string(),
                name_in_script: "invoice".to_string(),
                dependency_type: 999,
                column: String::new(),
                operation: None,
                via_table: String::new(),
            }],
            enforcement: Default::default(),
            });

        assert!(script.is_err());
    }

    #[test]
    fn quantity_effect_dependency_remains_client_evaluable() {
        let script = FormTableScript::try_from(StoredTableScript {
            id: 1,
            target_column: "processed".to_string(),
            target_column_type: "int".to_string(),
            script: r#"(quantity-add "product" "stock" 5)"#.to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![PbScriptDependency {
                target_table: "product".to_string(),
                link_column: "product".to_string(),
                name_in_script: "product".to_string(),
                dependency_type: common::proto::kompress::table_script::ScriptDependencyKind::LedgerEffect.into(),
                column: "stock".to_string(),
                operation: Some(common::proto::kompress::table_script::script_dependency::Operation::LedgerOperation(
                    common::proto::kompress::table_script::LedgerEffectOperation::Add.into(),
                )),
                via_table: String::new(),
            }],
            enforcement: Default::default(),
        });

        let script = script.expect("valid ledger dependency");
        assert!(script.client_evaluable);
        assert!(matches!(
            script.dependencies[0].kind,
            FormScriptDependencyKind::LedgerEffect { .. }
        ));
    }

    #[test]
    fn clears_dependent_script_fields_recursively() {
        let mut form = FormState::new(
            "finance".to_string(),
            "invoice".to_string(),
            vec![
                make_field("left", FieldType::Numeric, false),
                make_field("subtotal", FieldType::Numeric, false),
                make_field("grand_total", FieldType::Numeric, false),
            ],
        );
        form.values = vec!["1".to_string(), "5".to_string(), "9".to_string()];
        form.sync_baseline();
        form.set_table_scripts(vec![
            FormTableScript {
                enforcement: Default::default(),
                id: 1,
                target_column: "subtotal".to_string(),
                target_column_type: FieldType::Numeric,
                script: "(decimal-add 1 1)".to_string(),
                description: String::new(),
                display_equation: String::new(),
                dependencies: vec![FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: String::new(),
                    name_in_script: "invoice".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "left".to_string(),
                    },
                }],
                client_evaluable: true,
            },
            FormTableScript {
                enforcement: Default::default(),
                id: 2,
                target_column: "grand_total".to_string(),
                target_column_type: FieldType::Numeric,
                script: "(decimal-add 1 1)".to_string(),
                description: String::new(),
                display_equation: String::new(),
                dependencies: vec![FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: String::new(),
                    name_in_script: "invoice".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "subtotal".to_string(),
                    },
                }],
                client_evaluable: true,
            },
        ]);

        form.set_field_value_with_mode(0, "2".to_string(), true);
        clear_dependent_script_fields(&mut form, 0);

        assert_eq!(form.values[1], "");
        assert_eq!(form.values[2], "");
        assert!(form.has_unsaved_changes());
    }

    #[test]
    fn clears_cross_table_dependency_when_foreign_key_changes() {
        let mut form = FormState::new(
            "finance".to_string(),
            "invoice".to_string(),
            vec![
                make_field("department", FieldType::BigInt, true),
                make_field("total", FieldType::Numeric, false),
            ],
        );
        form.values = vec!["7".to_string(), "42".to_string()];
        form.set_table_scripts(vec![FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "total".to_string(),
            target_column_type: FieldType::Numeric,
            script: "(decimal-add 1 1)".to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "department".to_string(),
                link_column: "department".to_string(),
                name_in_script: "department".to_string(),
                kind: FormScriptDependencyKind::ColumnAccess {
                    column: "bonus".to_string(),
                },
            }],
            client_evaluable: true,
        }]);

        clear_dependent_script_fields(&mut form, 0);

        assert_eq!(form.values[1], "");
    }

    #[test]
    fn failed_script_calculation_publishes_no_partial_values() {
        let mut form = FormState::new(
            "finance".to_string(),
            "invoice".to_string(),
            vec![
                make_field("department", FieldType::BigInt, true),
                make_field("total", FieldType::Numeric, false),
            ],
        );
        form.values = vec!["7".to_string(), "42".to_string()];
        form.set_table_scripts(vec![FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "total".to_string(),
            target_column_type: FieldType::Numeric,
            script: r#"(steel_get_column "department" "bonus")"#.to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "department".to_string(),
                link_column: "department".to_string(),
                name_in_script: "department".to_string(),
                kind: FormScriptDependencyKind::ColumnAccess {
                    column: "bonus".to_string(),
                },
            }],
            client_evaluable: true,
        }]);

        let (values, error) = compute_script_field_updates(form);

        assert!(values.is_empty());
        assert!(error.is_some_and(|error| error.contains("not hydrated")));
    }

    #[test]
    fn money_target_rounding_reaches_both_form_computation_paths() {
        use common::proto::kompress::table_definition::MoneyRounding;
        let mut form = FormState::new(
            "finance".to_string(),
            "invoice".to_string(),
            vec![make_field("total", FieldType::Money, false)],
        );
        form.table_column_currencies.insert(
            "invoice".to_string(),
            HashMap::from([("total".to_string(), "EUR".to_string())]),
        );
        form.column_money_rounding.insert("total".to_string(), MoneyRounding::HalfUp);
        form.set_table_scripts(vec![FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: "total".to_string(),
            target_column_type: FieldType::Money,
            script: r#"(money-div (money-new "EUR" (decimal "0.03")) 2)"#.to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: Vec::new(),
            client_evaluable: true,
        }]);
        let mut provider = FormComputedProvider::from_form_state(&form);
        assert_eq!(provider.compute_field(ComputedContext {
            field_values: &[""],
            target_field: 0,
            current_field: None,
        }), "0.02");
        recompute_script_fields(&mut form, true).unwrap();
        assert_eq!(form.values[0], "0.02");
    }


    fn loop_test_script(target: &str, target_type: &str, source: &str, inputs: &[&str]) -> FormTableScript {
        FormTableScript {
            enforcement: Default::default(),
            id: 1,
            target_column: target.to_string(),
            target_column_type: FieldType::parse(target_type).unwrap(),
            script: source.to_string(),
            description: String::new(),
            display_equation: String::new(),
            dependencies: inputs.iter().map(|column| FormScriptDependency {
                target_table: "invoice".to_string(),
                link_column: String::new(),
                name_in_script: "invoice".to_string(),
                kind: FormScriptDependencyKind::ColumnAccess { column: (*column).to_string() },
            }).collect(),
            client_evaluable: true,
        }
    }

    #[test]
    fn script_loop_accepts_successful_retries_after_a_missing_money_input() {
        let mut form = FormState::new(
            "finance".to_string(), "invoice".to_string(),
            vec![make_field("amount", FieldType::Int, false), make_field("subtotal", FieldType::Money, false), make_field("total", FieldType::Money, false)],
        );
        form.values = vec!["7".to_string(), String::new(), String::new()];
        form.table_column_currencies.insert("invoice".to_string(), HashMap::from([
            ("subtotal".to_string(), "EUR".to_string()), ("total".to_string(), "EUR".to_string()),
        ]));
        form.set_table_scripts(vec![
            loop_test_script("total", "MONEY", r#"(money-mul @subtotal 2)"#, &["subtotal"]),
            loop_test_script("subtotal", "MONEY", r#"(money-new "EUR" (decimal-add @amount 1))"#, &["amount"]),
        ]);
        form.sync_baseline();

        recompute_script_fields(&mut form, true).expect("the later subtotal calculation resolves the first-pass error");

        assert_eq!(form.values, vec!["7", "8.00", "16.00"]);
        assert!(!form.has_unsaved_changes());
    }

    #[test]
    fn script_loop_rejects_nonconvergence_without_applying_intermediate_values() {
        let mut form = FormState::new(
            "finance".to_string(), "invoice".to_string(),
            vec![make_field("first", FieldType::Int, false), make_field("second", FieldType::Int, false)],
        );
        form.values = vec!["0".to_string(), "0".to_string()];
        form.set_table_scripts(vec![
            loop_test_script("first", "INT", "(decimal-add @second 1)", &["second"]),
            loop_test_script("second", "INT", "(decimal-add @first 1)", &["first"]),
        ]);
        form.sync_baseline();

        let error = recompute_script_fields(&mut form, true).expect_err("these equations cannot converge");

        assert!(error.contains("did not converge"));
        assert_eq!(form.values, vec!["0", "0"]);
        assert!(!form.has_unsaved_changes());
        let (updates, error) = compute_script_field_updates(form);
        assert!(updates.is_empty());
        assert!(error.is_some_and(|error| error.contains("did not converge")));
    }

    #[test]
    fn script_loop_persistent_errors_leave_successful_targets_unchanged() {
        let mut form = FormState::new(
            "finance".to_string(), "invoice".to_string(),
            vec![make_field("first", FieldType::Int, false), make_field("second", FieldType::Text, false)],
        );
        form.values = vec!["10".to_string(), "saved".to_string()];
        form.set_table_scripts(vec![
            loop_test_script("first", "INT", "(decimal-add 1 2)", &[]),
            loop_test_script("second", "TEXT", r#"(steel_get_column "invoice" "secret")"#, &[]),
        ]);
        form.sync_baseline();

        let error = recompute_script_fields(&mut form, true).expect_err("an undeclared column remains an error");

        assert!(error.contains("undeclared column"));
        assert_eq!(form.values, vec!["10", "saved"]);
        assert!(!form.has_unsaved_changes());
    }

    #[test]
    fn script_loop_accepts_a_stable_cycle() {
        let mut form = FormState::new(
            "finance".to_string(), "invoice".to_string(),
            vec![make_field("first", FieldType::Int, false), make_field("second", FieldType::Int, false)],
        );
        form.values = vec!["1".to_string(), "1".to_string()];
        form.set_table_scripts(vec![
            loop_test_script("first", "INT", "@second", &["second"]),
            loop_test_script("second", "INT", "@first", &["first"]),
        ]);
        form.sync_baseline();

        recompute_script_fields(&mut form, true).expect("an already consistent cycle is valid");

        assert_eq!(form.values, vec!["1", "1"]);
        assert!(!form.has_unsaved_changes());
    }

    fn hidden_target_form() -> FormState {
        let mut form = FormState::new(
            "finance".to_string(), "invoice".to_string(),
            vec![make_field("amount", FieldType::Int, false), make_field("total", FieldType::Int, false)],
        );
        form.values = vec!["10".to_string(), String::new()];
        form.table_column_types.get_mut("invoice").unwrap().extend([
            ("discount".to_string(), FieldType::Int), ("net".to_string(), FieldType::Int),
        ]);
        form.set_table_scripts(vec![
            loop_test_script("total", "INT", "(decimal-mul @net 2)", &["net"]),
            loop_test_script("net", "INT", "(decimal-sub @amount @discount)", &["amount", "discount"]),
        ]);
        form
    }

    #[test]
    fn hidden_targets_feed_visible_scripts_from_the_stored_row() {
        let mut form = hidden_target_form();
        form.stored_row_data = HashMap::from([
            ("discount".to_string(), "3".to_string()), ("net".to_string(), "0".to_string()),
        ]);

        recompute_script_fields(&mut form, true).expect("the hidden net is calculated for the total");

        assert_eq!(form.values, vec!["10", "14"]);
        assert_eq!(form.hidden_script_values, HashMap::from([("net".to_string(), "7".to_string())]));
    }

    #[test]
    fn scripts_read_current_link_projections_over_the_stored_row() {
        let mut form = FormState::new(
            "finance".to_string(), "invoice".to_string(),
            vec![
                make_field("product", FieldType::BigInt, true),
                make_field("price", FieldType::Int, false),
                make_field("total", FieldType::Int, false),
            ],
        );
        form.set_link_projection_fields(HashMap::from([(0, vec![(1, "price".to_string())])]));
        form.stored_row_data = HashMap::from([("price".to_string(), "5".to_string())]);
        form.values = vec!["2".to_string(), "9".to_string(), String::new()];
        form.set_table_scripts(vec![loop_test_script("total", "INT", "(decimal-mul @price 2)", &["price"])]);

        recompute_script_fields(&mut form, true).expect("the projected price is a script input");

        assert_eq!(form.values[2], "18");
        assert!(!form.canonical_row_data().unwrap().contains_key("price"));
    }

    #[test]
    fn hidden_inputs_missing_from_a_new_row_start_empty() {
        let mut form = FormState::new(
            "finance".to_string(), "invoice".to_string(),
            vec![make_field("amount", FieldType::Int, false), make_field("total", FieldType::Int, false)],
        );
        form.values = vec!["7".to_string(), String::new()];
        form.table_column_types.get_mut("invoice").unwrap().extend([
            ("note".to_string(), FieldType::Text), ("label".to_string(), FieldType::Text),
        ]);
        form.set_table_scripts(vec![
            loop_test_script("total", "INT", "(decimal-add @amount 1)", &["amount"]),
            loop_test_script("label", "TEXT", r#"(string-append "note: " (if (string? @note) @note ""))"#, &["note"]),
        ]);

        recompute_script_fields(&mut form, true).expect("an unstored hidden input starts empty without failing");

        assert_eq!(form.values, vec!["7", "8"]);
        assert_eq!(form.hidden_script_values["label"], "");
    }

    #[test]
    fn clearing_dependents_passes_through_hidden_targets() {
        let mut form = hidden_target_form();
        form.values[1] = "14".to_string();

        clear_dependent_script_fields(&mut form, 0);

        assert_eq!(form.values[1], "");
    }

    #[test]
    fn generated_link_edits_invalidate_copied_dependents_but_leave_manual_prices_alone() {
        use kompress_app::scripts::{CopiedColumn, LinkedValueSource};
        let mut form = FormState::new(
            "finance".into(), "invoice".into(),
            vec![
                make_field("selection", FieldType::Int, false),
                make_field("product", FieldType::Link("products".into()), true),
                make_field("price", FieldType::Int, false),
                make_field("total", FieldType::Int, false),
            ],
        );
        form.set_table_scripts(vec![
            loop_test_script("total", "int", "(decimal-mul @price 2)", &["price"]),
            loop_test_script("product", "link(products)", "@selection", &["selection"]),
        ]);
        form.linked_value_sources = vec![LinkedValueSource {
            link_column: "product".into(),
            target_table: "products".into(),
            columns: vec![CopiedColumn {
                output: "price".into(), source: "price".into(), overridable: true,
            }],
        }];
        form.values = vec!["2".into(), "1".into(), "9".into(), "18".into()];
        assert!(script_edits_need_hydration(&form));
        let mut pinned = form.clone();
        pinned.value_overrides.insert("price".into(), FormOverride {
            mode: OverrideMode::Manual, ..Default::default()
        });

        clear_dependent_script_fields(&mut form, 0);
        clear_dependent_script_fields(&mut pinned, 0);
        assert!(form.values[1].is_empty());
        assert!(form.values[3].is_empty());
        assert_eq!(pinned.values[2], "9");
        assert_eq!(pinned.values[3], "18");
        assert!(pinned.value_overrides["price"].is_manual());
    }

    fn copy_source(link: &str, copies: &[&str]) -> kompress_app::scripts::LinkedValueSource {
        kompress_app::scripts::LinkedValueSource {
            link_column: link.into(),
            target_table: format!("{link}s"),
            columns: copies.iter().map(|copy| kompress_app::scripts::CopiedColumn {
                output: (*copy).into(), source: (*copy).into(), overridable: true,
            }).collect(),
        }
    }

    /// Three pieces of product 2 for customer 1, as saved. The form does not
    /// show the copied price and discount, and no link is calculated.
    fn hidden_copy_form() -> FormState {
        let mut form = FormState::new(
            "finance".into(), "invoice".into(),
            vec![
                make_field("product", FieldType::Link("products".into()), true),
                make_field("customer", FieldType::Link("customers".into()), true),
                make_field("quantity", FieldType::Int, false),
                make_field("total", FieldType::Int, false),
            ],
        );
        form.table_column_types.get_mut("invoice").unwrap().extend([
            ("price".to_string(), FieldType::Int), ("discount".to_string(), FieldType::Int),
        ]);
        form.linked_value_sources = vec![copy_source("product", &["price"]), copy_source("customer", &["discount"])];
        form.set_table_scripts(vec![
            loop_test_script("total", "INT", "(decimal-mul @price @quantity)", &["price", "quantity"]),
        ]);
        form.id = 7;
        form.stored_row_data = [
            ("product", "2"), ("customer", "1"), ("price", "10"), ("discount", "5"), ("quantity", "3"), ("total", "30"),
        ].map(|(column, value)| (column.to_string(), value.to_string())).into();
        form.values = ["2", "1", "3", "30"].map(str::to_owned).to_vec();
        form.sync_baseline();
        form
    }

    fn total(form: &FormState) -> String {
        let mut form = form.clone();
        recompute_script_fields(&mut form, false).unwrap();
        form.values[3].clone()
    }

    fn links_to_load(form: &FormState) -> Vec<String> {
        copies_to_load(form).into_iter().map(|source| source.link_column).collect()
    }

    /// Hands the form what the linked records answered.
    fn load(form: &mut FormState, copies: &[(&str, &str)]) -> HashMap<String, String> {
        keep_hidden_copies(form, copies.iter()
            .map(|(column, value)| (column.to_string(), value.to_string())).collect())
    }

    #[test]
    fn a_hidden_copy_follows_its_link_without_any_calculated_link() {
        use tui_pages::canvas::DataProvider;
        let mut form = hidden_copy_form();
        assert!(!has_calculated_link(&form));
        assert!(links_to_load(&form).is_empty(), "the saved link has its copies in the saved row");
        assert_eq!(total(&form), "30");
        form.set_field_value(2, "4".into());
        assert!(links_to_load(&form).is_empty());
        assert_eq!(total(&form), "40");

        form.set_field_value(0, "5".into());
        assert_eq!(links_to_load(&form), ["product"]);
        assert_eq!(total(&form), "", "never the price of the old product");
        let kept = load(&mut form, &[("price", "12"), ("quantity", "99")]);
        assert_eq!(kept, HashMap::from([("price".to_string(), "12".to_string())]), "shown fields load on their own");
        assert_eq!(total(&form), "48");

        form.set_field_value(2, "5".into());
        assert!(links_to_load(&form).is_empty(), "another edit loads nothing again");
        assert_eq!(total(&form), "60");

        form.set_field_value(0, "6".into());
        assert_eq!(links_to_load(&form), ["product"]);
        assert_eq!(total(&form), "");
        form.set_field_value(0, "2".into());
        assert!(links_to_load(&form).is_empty());
        assert_eq!(total(&form), "50", "back at the saved product and its saved price");

        form.set_field_value(0, String::new());
        assert!(links_to_load(&form).is_empty(), "an empty link has nothing to load");
        assert_eq!(total(&form), "");
    }

    #[test]
    fn newer_values_of_the_same_record_reach_a_hidden_copy_once_accepted() {
        use common::domain::ReviewedLink;
        use tui_pages::canvas::DataProvider;
        let mut form = hidden_copy_form();
        let link = ReviewedLink::new(2, 8).unwrap();
        form.company_autocomplete.selected.insert(0, link);
        form.drop_hidden_copies(0);
        assert_eq!(links_to_load(&form), ["product"], "the record is the same, its accepted values are not");
        assert_eq!(form.accepted_links(), HashMap::from([("product".to_string(), link)]));
        assert_eq!(total(&form), "");

        load(&mut form, &[("price", "11")]);
        assert_eq!(total(&form), "33");
        form.set_field_value(2, "4".into());
        assert!(links_to_load(&form).is_empty());
        assert_eq!(total(&form), "44");

        // The save stored the accepted price and nothing is accepted any more.
        form.stored_row_data.insert("price".into(), "11".into());
        form.sync_baseline();
        form.drop_saved_copies();
        assert!(form.hidden_linked_values.is_empty());
        assert!(links_to_load(&form).is_empty());
        assert_eq!(total(&form), "44");
    }

    #[test]
    fn only_links_with_a_copy_that_scripts_read_are_loaded() {
        use tui_pages::canvas::DataProvider;
        let mut form = hidden_copy_form();
        form.set_field_value(1, "9".into());
        assert!(links_to_load(&form).is_empty(), "no script reads the discount");
        assert_eq!(total(&form), "30");
        form.set_field_value(0, "5".into());
        assert_eq!(links_to_load(&form), ["product"]);

        let mut aggregate = loop_test_script("total", "INT", "1", &[]);
        aggregate.dependencies.push(FormScriptDependency {
            target_table: "items".into(),
            link_column: String::new(),
            name_in_script: "items".into(),
            kind: FormScriptDependencyKind::RelatedAggregate {
                operation: AggregateOperation::Sum, column: Some("price".into()), via_table: "invoice".into(),
            },
        });
        form.set_table_scripts(vec![aggregate]);
        assert_eq!(links_to_load(&form), ["product", "customer"], "the server aggregates with the whole row");
    }

    #[test]
    fn a_manual_hidden_value_outlives_its_link() {
        use tui_pages::canvas::DataProvider;
        let mut form = hidden_copy_form();
        form.value_overrides.insert("price".into(), FormOverride {
            mode: OverrideMode::Manual, expected: Some("9".into()), live_expected: None,
        });
        form.sync_baseline();
        form.set_field_value(0, "5".into());
        assert!(links_to_load(&form).is_empty());
        assert_eq!(total(&form), "30");
        form.set_field_value(0, String::new());
        assert_eq!(total(&form), "30");
    }

    #[test]
    fn copies_below_a_hidden_copied_link_move_with_it() {
        use tui_pages::canvas::DataProvider;
        let mut form = hidden_copy_form();
        form.table_column_types.get_mut("invoice").unwrap().extend([
            ("category".to_string(), FieldType::Link("categorys".into())), ("rate".to_string(), FieldType::Int),
        ]);
        form.linked_value_sources = vec![copy_source("category", &["rate"]), copy_source("product", &["category"])];
        form.set_table_scripts(vec![
            loop_test_script("total", "INT", "(decimal-mul @rate @quantity)", &["rate", "quantity"]),
        ]);
        form.stored_row_data.extend([
            ("category".to_string(), "3".to_string()), ("rate".to_string(), "2".to_string()),
        ]);
        assert_eq!(total(&form), "6");

        form.set_field_value(0, "5".into());
        assert_eq!(links_to_load(&form), ["product", "category"]);
        assert_eq!(total(&form), "");
        load(&mut form, &[("category", "4"), ("rate", "6")]);
        assert!(links_to_load(&form).is_empty());
        assert_eq!(total(&form), "18");

        form.set_field_value(0, "2".into());
        assert!(form.hidden_linked_values.is_empty());
        assert_eq!(total(&form), "6");
    }

    #[test]
    fn a_company_that_was_only_typed_loads_nothing() {
        use tui_pages::canvas::DataProvider;
        let mut form = hidden_copy_form();
        form.fields[0].link_target_table = Some(common::company_registry::DIRECTORY_TABLE.into());
        form.set_field_value(0, "12345678".into());
        assert!(links_to_load(&form).is_empty(), "the typed number is no record");
        assert_eq!(total(&form), "");
    }

    #[test]
    fn a_link_changed_during_a_save_keeps_its_loaded_copy() {
        use tui_pages::canvas::DataProvider;
        let mut form = hidden_copy_form();
        form.set_field_value(0, "5".into());
        load(&mut form, &[("price", "12")]);

        // The finished save had stored the product chosen before.
        form.stored_row_data.extend([
            ("product".to_string(), "4".to_string()), ("price".to_string(), "8".to_string()),
        ]);
        form.drop_saved_copies();
        assert_eq!(total(&form), "36");
        form.stored_row_data.insert("product".into(), "5".into());
        form.drop_saved_copies();
        assert_eq!(total(&form), "24", "the saved row answers for its own link");
    }

    #[test]
    fn a_new_row_loads_the_hidden_copies_of_its_first_link() {
        use tui_pages::canvas::DataProvider;
        let mut form = hidden_copy_form();
        form.reset_to_empty();
        form.set_field_value(2, "3".into());
        assert!(links_to_load(&form).is_empty());
        form.set_field_value(0, "5".into());
        assert_eq!(links_to_load(&form), ["product"]);
        load(&mut form, &[("price", "12")]);
        assert_eq!(total(&form), "36");
    }

    #[test]
    fn related_aggregates_make_edits_hydrate() {
        let mut form = hidden_target_form();
        assert!(!script_edits_need_hydration(&form));

        let mut script = loop_test_script("total", "INT", "1", &[]);
        script.dependencies.push(FormScriptDependency {
            target_table: "items".to_string(),
            link_column: String::new(),
            name_in_script: "items".to_string(),
            kind: FormScriptDependencyKind::RelatedAggregate {
                operation: AggregateOperation::Sum,
                column: Some("price".to_string()),
                via_table: "invoice".to_string(),
            },
        });
        form.set_table_scripts(vec![script]);

        assert!(script_edits_need_hydration(&form));
    }

    fn overridable_form() -> FormState {
        let mut form = FormState::new(
            "finance".into(), "invoice".into(),
            ["price", "unit", "total", "note"].into_iter()
                .map(|column| make_field(column, FieldType::Int, false)).collect(),
        );
        let mut unit = loop_test_script("unit", "INT", "@price", &["price"]);
        unit.enforcement = common::blueprint::ScriptEnforcement::Overridable;
        form.set_table_scripts(vec![
            unit,
            loop_test_script("total", "INT", "(decimal-mul @unit 2)", &["unit"]),
        ]);
        form
    }

    #[test]
    fn edited_overridable_value_feeds_strict_scripts_until_reset() {
        use tui_pages::canvas::DataProvider;

        let mut form = overridable_form();
        assert!(!form.fields[1].is_computed);
        assert!(form.fields[2].is_computed);
        form.set_field_value(0, "10".into());
        recompute_script_fields(&mut form, false).unwrap();
        form.set_field_value(1, "7".into());
        form.set_field_value(3, "1".into());
        recompute_script_fields(&mut form, false).unwrap();

        assert_eq!(form.values, ["10", "7", "14", "1"]);
        assert!(form.value_overrides["unit"].is_manual());

        form.set_field_value(0, "12".into());
        recompute_script_fields(&mut form, false).unwrap();
        assert_eq!(form.values, ["12", "7", "14", "1"]);
        assert!(reset_value_override(&mut form, 1));
        recompute_script_fields(&mut form, false).unwrap();
        assert_eq!(form.values, ["12", "12", "24", "1"]);
        assert!(!form.value_overrides.contains_key("unit"));
    }

    #[test]
    fn a_recalculation_keeps_an_accepted_link_until_the_calculated_one_returns() {
        use common::company_registry::DIRECTORY_TABLE;
        use common::domain::ReviewedLink;
        use common::proto::kompress::tables_data::{OverrideSource, ValueOverride};

        let company = || FieldType::Link(DIRECTORY_TABLE.to_string());
        let mut form = FormState::new(
            "finance".into(), "invoice".into(),
            vec![make_field("supplier", company(), true), make_field("company", company(), true)],
        );
        form.fields[1].link_target_table = Some(DIRECTORY_TABLE.into());
        let mut script = loop_test_script("company", &company().to_string(), "@supplier", &["supplier"]);
        script.enforcement = common::blueprint::ScriptEnforcement::Overridable;
        form.set_table_scripts(vec![script]);
        form.id = 1;
        form.values = vec!["43".into(), "42".into()];
        initialize_value_overrides(&mut form, vec![ValueOverride {
            column: "company".into(), expected_value: "43".into(), actual_value: "42".into(),
            source: OverrideSource::Script as i32, ..Default::default()
        }]).unwrap();
        form.sync_baseline();
        let link = ReviewedLink::new(42, 8).unwrap();
        form.company_autocomplete.selected.insert(1, link);
        let accepted = HashMap::from([("company".to_string(), link)]);

        let mut candidate = form.clone();
        recompute_script_fields(&mut candidate, false).unwrap();
        assert_eq!(candidate.values, ["43", "42"]);
        assert_eq!(candidate.accepted_links(), accepted);

        assert!(reset_value_override(&mut candidate, 1));
        recompute_script_fields(&mut candidate, false).unwrap();
        assert_eq!(candidate.values, ["43", "43"]);
        assert!(candidate.accepted_links().is_empty(), "the calculated record was never reviewed");
        assert_eq!(form.accepted_links(), accepted);
    }

    #[test]
    fn save_sends_changed_inputs_and_manual_values_without_strict_previews() {
        use common::proto::kompress::common::{CellKind, cell_value::Kind, cell_write::Operation};
        use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
        use tui_pages::canvas::DataProvider;

        let mut form = overridable_form();
        form.id = 42;
        form.values = ["10", "10", "20", "3"].map(str::to_owned).to_vec();
        form.sync_baseline();
        form.set_field_value(1, "7".into());
        form.set_field_value(3, String::new());
        recompute_script_fields(&mut form, false).unwrap();
        assert_eq!(form.script_row_data().unwrap()["total"], "14");

        let schema = TableStructureResponse { columns: form.fields.iter().map(|field| TableColumn {
            name: field.data_key.clone(), field_type: "int".into(), cell_kind: CellKind::Integer as i32,
            ..Default::default()
        }).collect() };
        let inputs = form.canonical_row_data().unwrap();
        assert!(!inputs.contains_key("total"));
        let writes = form.convert_save_data(&inputs, &schema).unwrap();
        assert_eq!(writes.len(), 2);
        assert!(matches!(&writes["unit"].operation, Some(Operation::Manual(value)) if value.kind == Some(Kind::Integer(7))));
        assert!(matches!(writes["note"].plain_value().unwrap().kind, Some(Kind::Empty(_))));
    }

    #[test]
    fn a_manual_script_equal_to_the_result_and_its_reset_are_distinct_writes() {
        use common::proto::kompress::common::{CellKind, cell_value::Kind, cell_write::Operation};
        use common::proto::kompress::table_structure::{TableColumn, TableStructureResponse};
        use tui_pages::canvas::DataProvider;

        let mut form = overridable_form();
        form.id = 1;
        form.values = ["10", "10", "20", "0"].map(str::to_owned).to_vec();
        initialize_value_overrides(&mut form, Vec::new()).unwrap();
        form.sync_baseline();
        let schema = TableStructureResponse { columns: vec![TableColumn {
            name: "unit".into(), field_type: "int".into(), cell_kind: CellKind::Integer as i32,
            ..Default::default()
        }], ..Default::default() };
        let intent = |form: &FormState| form.convert_save_data(
            &HashMap::from([("unit".to_string(), form.values[1].clone())]), &schema,
        ).unwrap().remove("unit").unwrap().operation.unwrap();
        form.set_field_value(1, "1".into());
        form.set_field_value(1, "10".into());
        recompute_script_fields(&mut form, false).unwrap();
        assert!(form.has_unsaved_changes);
        assert!(matches!(intent(&form), Operation::Manual(value) if value.kind == Some(Kind::Integer(10))));
        form.sync_baseline();
        assert!(reset_value_override(&mut form, 1));
        recompute_script_fields(&mut form, false).unwrap();
        assert!(form.has_unsaved_changes);
        assert!(matches!(intent(&form), Operation::Automatic(_)));
        form.id = 0;
        form.sync_baseline();
        assert!(matches!(intent(&form), Operation::Automatic(_)));
    }

    #[test]
    fn loaded_pin_survives_price_drift_until_edit_or_dependency_change() {
        use tui_pages::canvas::DataProvider;

        let mut form = overridable_form();
        form.id = 1;
        form.values = ["10", "7", "14", "0"].map(str::to_owned).to_vec();
        initialize_value_overrides(&mut form, Vec::new()).unwrap();
        recompute_script_fields(&mut form, false).unwrap();

        let pin = &form.value_overrides["unit"];
        assert!(!pin.is_manual());
        assert_eq!(pin.live_expected.as_deref(), Some("10"));
        assert_eq!(&form.values[1], "7");
        form.set_field_value(1, "8".into());
        assert!(form.value_overrides["unit"].is_manual());

        initialize_value_overrides(&mut form, Vec::new()).unwrap();
        form.set_field_value(0, "11".into());
        recompute_script_fields(&mut form, false).unwrap();
        assert_eq!(&form.values[1], "11");
        assert!(!form.value_overrides.contains_key("unit"));
    }

    #[test]
    fn a_missing_or_invalid_stored_override_source_is_rejected() {
        let mut form = overridable_form();
        form.id = 1;
        for source in [0, -1, 4] {
            let value = common::proto::kompress::tables_data::ValueOverride {
                column: "unit".into(), source, ..Default::default()
            };
            assert!(initialize_value_overrides(&mut form, vec![value]).is_err());
        }
    }

    #[test]
    fn historical_override_displays_recorded_expected_and_resets_to_live_expected() {
        let mut form = overridable_form();
        form.id = 1;
        form.values = ["10", "7", "14", "0"].map(str::to_owned).to_vec();
        initialize_value_overrides(&mut form, vec![
            common::proto::kompress::tables_data::ValueOverride {
                column: "unit".into(), expected_value: "9".into(), actual_value: "7".into(),
                overridden_at: "2026-11-21T00:00:00Z".into(),
                overridden_by: None,
                source: common::proto::kompress::tables_data::OverrideSource::Script as i32,
            },
        ]).unwrap();
        form.sync_baseline();
        recompute_script_fields(&mut form, false).unwrap();

        assert_eq!(form.value_overrides["unit"].expected.as_deref(), Some("9"));
        assert!(reset_value_override(&mut form, 1));
        recompute_script_fields(&mut form, false).unwrap();
        assert_eq!(form.values, ["10", "10", "20", "0"]);
        assert!(!form.value_overrides.contains_key("unit"));
    }
}
