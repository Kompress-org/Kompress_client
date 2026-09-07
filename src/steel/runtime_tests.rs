mod tests {
    use super::*;

    fn context(
        column_values: HashMap<(String, String), ScriptValue>,
        aggregate_values: HashMap<(AggregateOperation, String, String, String), ScriptValue>,
        present_variables: &[&str],
        target_money_currency: Option<&str>,
    ) -> ClientSteelContext {
        ClientSteelContext::new(
            column_values,
            aggregate_values,
            present_variables
                .iter()
                .map(|value| (*value).to_string())
                .collect(),
            target_money_currency.map(str::to_string),
        )
    }

    #[test]
    fn expands_same_table_reference_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand("(+ @amount @tax)", "invoice"),
            r#"(+ (steel_get_column "invoice" "amount") (steel_get_column "invoice" "tax"))"#
        );
    }

    #[test]
    fn expands_cross_table_reference_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand("(+ @invoice.amount @department.bonus)", "invoice"),
            r#"(+ (steel_get_column "invoice" "amount") (steel_get_column "department" "bonus"))"#
        );
    }

    #[test]
    fn expands_related_aggregate_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand(
                "(+ @sum(c.amount via m) @count_distinct(c.code via m))",
                "b",
            ),
            r#"(+ (steel_related_aggregate "sum" "c" "amount" "m") (steel_related_aggregate "count_distinct" "c" "code" "m"))"#
        );
        assert_eq!(
            expand_script_reference_shorthand("(if @exists(c via m) @count_rows(c via m) 0)", "b"),
            r#"(if (steel_related_exists "c" "m") (steel_related_count_rows "c" "m") 0)"#
        );
        assert_eq!(
            expand_script_reference_shorthand("@sum(c.amount)", "b"),
            "@sum(c.amount)"
        );
    }

    #[test]
    fn expands_quantity_ledger_effect_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand(
                "@add(product.stock @quantity)",
                "delivery"
            ),
            r#"(quantity-add "product" "stock" (steel_get_column "delivery" "quantity"))"#
        );
        assert_eq!(
            expand_script_reference_shorthand("@sub(product.stock 5)", "delivery"),
            r#"(quantity-subtract "product" "stock" 5)"#
        );
    }

    #[test]
    fn does_not_expand_aggregate_text_inside_strings() {
        assert_eq!(
            expand_script_reference_shorthand(r#""@sum(c.amount)""#, "b"),
            r#""@sum(c.amount)""#
        );
    }

    #[test]
    fn executes_related_aggregate_from_prepared_context() {
        let result = execute_client_script_typed(
            "(+ @sum(d.amount via m) @fee)",
            "b",
            context(
                HashMap::from([(
                    ("b".to_string(), "fee".to_string()),
                    ScriptValue::Plain("4".to_string()),
                )]),
                HashMap::from([(
                    (
                        AggregateOperation::Sum,
                        "d".to_string(),
                        "amount".to_string(),
                        "m".to_string(),
                    ),
                    ScriptValue::Plain("6".to_string()),
                )]),
                &["fee"],
                None,
            ),
        );

        assert_eq!(
            result.expect("script should execute").as_deref(),
            Some("10")
        );
    }

    #[test]
    fn preserves_empty_aggregate_as_no_value() {
        let result = execute_client_script_typed(
            "@sum(d.amount via m)",
            "b",
            context(
                HashMap::new(),
                HashMap::from([(
                    (
                        AggregateOperation::Sum,
                        "d".to_string(),
                        "amount".to_string(),
                        "m".to_string(),
                    ),
                    ScriptValue::Plain(String::new()),
                )]),
                &[],
                None,
            ),
        );

        assert_eq!(result.expect("script should execute").as_deref(), Some(""));
    }

    #[test]
    fn row_values_are_not_exposed_as_bare_bindings() {
        let result = execute_client_script_typed(
            "foo",
            "invoice",
            context(HashMap::new(), HashMap::new(), &["foo"], None),
        );

        assert!(result.is_err());
    }

    #[test]
    fn script_global_definitions_are_rejected() {
        let result = execute_client_script_typed(
            r#"(begin (define leaked "x") leaked)"#,
            "invoice",
            ClientSteelContext::default(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn money_uses_explicit_operations_and_preserves_currency() {
        let price = script_value("10", Some("money"), Some("EUR")).unwrap();
        let result = execute_client_script_typed(
            r#"(money-mul (steel_get_column "invoice" "price") (+ "1" "1.5"))"#,
            "invoice",
            context(
                HashMap::from([(("invoice".to_string(), "price".to_string()), price)]),
                HashMap::new(),
                &["price"],
                Some("EUR"),
            ),
        )
        .expect("money script should execute");

        assert_eq!(result.as_deref(), Some("25.0"));
    }

    #[test]
    fn decimal_arithmetic_cannot_consume_money() {
        let price = script_value("10", Some("money"), Some("EUR")).unwrap();
        let result = execute_client_script_typed(
            r#"(+ (steel_get_column "invoice" "price") "1")"#,
            "invoice",
            context(
                HashMap::from([(("invoice".to_string(), "price".to_string()), price)]),
                HashMap::new(),
                &["price"],
                Some("EUR"),
            ),
        );

        assert!(result.is_err());
    }

    #[test]
    fn money_amount_can_feed_decimal_arithmetic() {
        let price = script_value("10", Some("money"), Some("EUR")).unwrap();
        let result = execute_client_script_typed(
            r#"(+ (money-amount (steel_get_column "invoice" "price") "EUR") "2.5")"#,
            "invoice",
            context(
                HashMap::from([(("invoice".to_string(), "price".to_string()), price)]),
                HashMap::new(),
                &["price"],
                None,
            ),
        )
        .expect("money amount should feed decimal arithmetic");

        assert_eq!(result.as_deref(), Some("12.5"));
    }

    #[test]
    fn money_amount_rejects_unexpected_currency() {
        let price = script_value("10", Some("money"), Some("EUR")).unwrap();
        let result = execute_client_script_typed(
            r#"(money-amount (steel_get_column "invoice" "price") "USD")"#,
            "invoice",
            context(
                HashMap::from([(("invoice".to_string(), "price".to_string()), price)]),
                HashMap::new(),
                &["price"],
                None,
            ),
        );

        assert!(result.is_err());
    }
}
