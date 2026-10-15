mod tests {
    use super::*;
    use crate::pages::forms::FieldDefinition;

    fn make_field(name: &str, data_type: &str, is_link: bool) -> FieldDefinition {
        FieldDefinition {
            original_display_name: name.to_string(),
            display_name: name.to_string(),
            data_key: name.to_string(),
            data_type: data_type.to_string(),
            is_link,
            is_computed: false,
            link_target_table: None,
        }
    }

    fn aggregate_dependency_cache(
        operation: AggregateOperation,
        value: &str,
        field_type: Option<&str>,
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
                    value: value.to_string(),
                    field_type: field_type.map(str::to_string),
                    currency: currency.map(str::to_string),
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
                make_field("left", "NUMERIC(10,2)", false),
                make_field("right", "NUMERIC(10,2)", false),
                make_field("total", "NUMERIC(10,2)", false),
            ],
        );
        form.values = vec!["1".to_string(), "2".to_string(), String::new()];
        form.table_column_types.insert(
            "invoice".to_string(),
            HashMap::from([
                ("left".to_string(), "NUMERIC(10,2)".to_string()),
                ("right".to_string(), "NUMERIC(10,2)".to_string()),
                ("total".to_string(), "NUMERIC(10,2)".to_string()),
            ]),
        );
        form.set_table_scripts(vec![FormTableScript {
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "NUMERIC(10,2)".to_string(),
            script:
                r#"(+ (steel_get_column "invoice" "left") (steel_get_column "invoice" "right"))"#
                    .to_string(),
            description: String::new(),
            dependencies: vec![
                FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: "invoice".to_string(),
                    name_in_script: "invoice".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "left".to_string(),
                    },
                },
                FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: "invoice".to_string(),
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
                make_field("department", "BIGINT", true),
                make_field("amount", "NUMERIC(10,2)", false),
                make_field("total", "NUMERIC(10,2)", false),
            ],
        );
        form.values = vec!["7".to_string(), "5".to_string(), String::new()];
        form.table_column_types.insert(
            "invoice".to_string(),
            HashMap::from([
                ("department".to_string(), "BIGINT".to_string()),
                ("amount".to_string(), "NUMERIC(10,2)".to_string()),
                ("total".to_string(), "NUMERIC(10,2)".to_string()),
            ]),
        );
        form.table_column_types.insert(
            "department".to_string(),
            HashMap::from([("bonus".to_string(), "NUMERIC(10,2)".to_string())]),
        );
        form.script_dependency_cache.column_values.insert(
            ("department".to_string(), 7, "bonus".to_string()),
            HydratedScriptValue {
                value: "2".to_string(),
                field_type: Some("NUMERIC(10,2)".to_string()),
                currency: None,
            },
        );
        form.set_table_scripts(vec![FormTableScript {
            id: 2,
            target_column: "total".to_string(),
            target_column_type: "NUMERIC(10,2)".to_string(),
            script: r#"(+ (steel_get_column "invoice" "amount") (steel_get_column "department" "bonus"))"#
                .to_string(),
            description: String::new(),
            dependencies: vec![
                FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: "invoice".to_string(),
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
                make_field("odberatel", "BIGINT", true),
                make_field("dodavatel", "BIGINT", true),
                make_field("total", "NUMERIC(10,2)", false),
            ],
        );
        form.values = vec!["7".to_string(), "9".to_string(), String::new()];
        form.table_column_types.insert(
            "faktura".to_string(),
            HashMap::from([
                ("odberatel".to_string(), "BIGINT".to_string()),
                ("dodavatel".to_string(), "BIGINT".to_string()),
                ("total".to_string(), "NUMERIC(10,2)".to_string()),
            ]),
        );
        form.table_column_types.insert(
            "adresar".to_string(),
            HashMap::from([("zlava".to_string(), "NUMERIC(10,2)".to_string())]),
        );
        for (row_id, value) in [(7, "2"), (9, "40")] {
            form.script_dependency_cache.column_values.insert(
                ("adresar".to_string(), row_id, "zlava".to_string()),
                HydratedScriptValue {
                    value: value.to_string(),
                    field_type: Some("NUMERIC(10,2)".to_string()),
                    currency: None,
                },
            );
        }
        form.set_table_scripts(vec![FormTableScript {
            id: 3,
            target_column: "total".to_string(),
            target_column_type: "NUMERIC(10,2)".to_string(),
            script: r#"(+ (steel_get_column "odberatel" "zlava") (steel_get_column "dodavatel" "zlava"))"#
                .to_string(),
            description: String::new(),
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
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "TEXT".to_string(),
            script: r#"(steel_get_column "invoice" "secret")"#.to_string(),
            description: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "invoice".to_string(),
                link_column: "invoice".to_string(),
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
                ("amount".to_string(), "NUMERIC(10,2)".to_string()),
                ("secret".to_string(), "TEXT".to_string()),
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
            id: 1,
            target_column: "item_count".to_string(),
            target_column_type: "NUMERIC(10,2)".to_string(),
            script: r#"(+ @count(items.price via invoice) "1")"#.to_string(),
            description: String::new(),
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
        let dependency_cache = aggregate_dependency_cache(AggregateOperation::Count, "3", Some("money"), Some("EUR"));
        let table_column_types = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), "money".to_string())]),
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
            id: 1,
            target_column: "minimum".to_string(),
            target_column_type: "TEXT".to_string(),
            script: "@min(items.price via invoice)".to_string(),
            description: String::new(),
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
        let dependency_cache = aggregate_dependency_cache(AggregateOperation::Min, "", Some("money"), Some("EUR"));
        let table_column_types = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), "money".to_string())]),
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
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "money".to_string(),
            script: "@sum(items.price via invoice)".to_string(),
            description: String::new(),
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
            aggregate_dependency_cache(AggregateOperation::Sum, "12.5", Some("money"), Some("EUR"));
        let table_column_types = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), "money".to_string())]),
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

        assert_eq!(result.as_deref(), Some("12.5"));
    }

    #[test]
    fn bigint_same_table_dependency_is_rejected_before_execution() {
        let script = FormTableScript {
            id: 1,
            target_column: "copy".to_string(),
            target_column_type: "TEXT".to_string(),
            script: "@id".to_string(),
            description: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "invoice".to_string(),
                link_column: "invoice".to_string(),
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
            HashMap::from([("id".to_string(), "BIGINT".to_string())]),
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
            target_column_type: "TEXT".to_string(),
            script: "\"value\"".to_string(),
            description: String::new(),
            dependencies: vec![PbScriptDependency {
                target_table: "invoice".to_string(),
                link_column: "invoice".to_string(),
                name_in_script: "invoice".to_string(),
                dependency_type: 999,
                column: String::new(),
                operation: None,
                via_table: String::new(),
            }],
            });

        assert!(script.is_err());
    }

    #[test]
    fn quantity_effect_dependency_remains_client_evaluable() {
        let script = FormTableScript::try_from(StoredTableScript {
            id: 1,
            target_column: "processed".to_string(),
            target_column_type: "INT".to_string(),
            script: r#"(quantity-add "product" "stock" "5")"#.to_string(),
            description: String::new(),
            dependencies: vec![PbScriptDependency {
                target_table: "product".to_string(),
                link_column: "product".to_string(),
                name_in_script: "product".to_string(),
                dependency_type: common::proto::komp_ac::table_script::ScriptDependencyKind::LedgerEffect.into(),
                column: "stock".to_string(),
                operation: Some(common::proto::komp_ac::table_script::script_dependency::Operation::LedgerOperation(
                    common::proto::komp_ac::table_script::LedgerEffectOperation::Add.into(),
                )),
                via_table: String::new(),
            }],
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
                make_field("left", "NUMERIC(10,2)", false),
                make_field("subtotal", "NUMERIC(10,2)", false),
                make_field("grand_total", "NUMERIC(10,2)", false),
            ],
        );
        form.values = vec!["1".to_string(), "5".to_string(), "9".to_string()];
        form.sync_baseline();
        form.set_table_scripts(vec![
            FormTableScript {
                id: 1,
                target_column: "subtotal".to_string(),
                target_column_type: "NUMERIC(10,2)".to_string(),
                script: "(+ 1 1)".to_string(),
                description: String::new(),
                dependencies: vec![FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: "invoice".to_string(),
                    name_in_script: "invoice".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "left".to_string(),
                    },
                }],
                client_evaluable: true,
            },
            FormTableScript {
                id: 2,
                target_column: "grand_total".to_string(),
                target_column_type: "NUMERIC(10,2)".to_string(),
                script: "(+ 1 1)".to_string(),
                description: String::new(),
                dependencies: vec![FormScriptDependency {
                    target_table: "invoice".to_string(),
                    link_column: "invoice".to_string(),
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
                make_field("department", "BIGINT", true),
                make_field("total", "NUMERIC(10,2)", false),
            ],
        );
        form.values = vec!["7".to_string(), "42".to_string()];
        form.set_table_scripts(vec![FormTableScript {
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "NUMERIC(10,2)".to_string(),
            script: "(+ 1 1)".to_string(),
            description: String::new(),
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
                make_field("department", "BIGINT", true),
                make_field("total", "NUMERIC(10,2)", false),
            ],
        );
        form.values = vec!["7".to_string(), "42".to_string()];
        form.set_table_scripts(vec![FormTableScript {
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "NUMERIC(10,2)".to_string(),
            script: r#"(steel_get_column "department" "bonus")"#.to_string(),
            description: String::new(),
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
        use common::proto::komp_ac::table_definition::MoneyRounding;
        let mut form = FormState::new(
            "finance".to_string(),
            "invoice".to_string(),
            vec![make_field("total", "MONEY", false)],
        );
        form.table_column_currencies.insert(
            "invoice".to_string(),
            HashMap::from([("total".to_string(), "EUR".to_string())]),
        );
        form.column_money_rounding.insert("total".to_string(), MoneyRounding::HalfUp);
        form.set_table_scripts(vec![FormTableScript {
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "MONEY".to_string(),
            script: r#"(money-div (money-new "EUR" "0.03") "2.0000000000000000000000000001")"#.to_string(),
            description: String::new(),
            dependencies: Vec::new(),
            client_evaluable: true,
        }]);
        let mut provider = FormComputedProvider::from_form_state(&form);
        assert_eq!(provider.compute_field(ComputedContext {
            field_values: &[""],
            target_field: 0,
            current_field: None,
        }), "0.01");
        recompute_script_fields(&mut form, true).unwrap();
        assert_eq!(form.values[0], "0.01");
    }

}
