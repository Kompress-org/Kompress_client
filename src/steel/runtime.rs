use regex::Regex;
use rust_decimal::Decimal;
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::{Arc, Mutex, Once, OnceLock, RwLock};
use steel::rvals::{FromSteelVal, IntoSteelVal, SteelVal};
use steel::steel_vm::engine::{Engine, GlobalCheckpoint};
use steel::steel_vm::register_fn::RegisterFn;
use steel_decimal::SteelDecimal;
use steel_decimal::registry::FunctionRegistry;

use super::money::{
    SteelMoney, money_abs, money_add, money_amount, money_div, money_eq, money_gt, money_gte,
    money_lt, money_lte, money_mul, money_new, money_sub,
};

const PROHIBITED_TYPES: &[&str] = &["BIGINT", "DATE", "TIMESTAMPTZ"];
type SharedClientSteelContext = Arc<RwLock<ClientSteelContext>>;

#[derive(Debug, Clone, Default)]
pub(crate) struct ClientSteelContext {
    column_values: HashMap<(String, String), ScriptValue>,
    aggregate_values: HashMap<(String, String, String, String), ScriptValue>,
    present_variables: HashSet<String>,
    target_money_currency: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum ScriptValue {
    Plain(String),
    Money(SteelMoney),
}

struct ClientSteelRuntime {
    vm: Engine,
    context: SharedClientSteelContext,
    baseline: GlobalCheckpoint,
}

pub fn warm_client_runtime() {
    static WARM_CLIENT_RUNTIME: Once = Once::new();

    WARM_CLIENT_RUNTIME.call_once(|| {
        let builder = std::thread::Builder::new().name("client-steel-warmup".to_string());
        if builder
            .spawn(|| {
                let _ = shared_runtime();
            })
            .is_err()
        {
            let _ = shared_runtime();
        }
    });
}

pub(crate) fn execute_client_script_typed(
    script: &str,
    current_table: &str,
    context: ClientSteelContext,
) -> Result<Option<String>, String> {
    super::script_safety::validate_script_is_read_only(script)
        .map_err(|error| format!("Unsafe Steel script rejected: {error}"))?;
    let runtime = shared_runtime();
    let mut runtime = match runtime.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    runtime.execute(script, current_table, context)
}

pub fn expand_script_reference_shorthand(script: &str, current_table: &str) -> String {
    let chars = script.chars().collect::<Vec<_>>();
    let mut output = String::with_capacity(script.len());
    let mut idx = 0;
    let mut in_string = false;
    let mut escaped = false;

    while idx < chars.len() {
        let ch = chars[idx];

        if in_string {
            output.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            idx += 1;
            continue;
        }

        if ch == '"' {
            in_string = true;
            output.push(ch);
            idx += 1;
            continue;
        }

        if ch != '@' {
            output.push(ch);
            idx += 1;
            continue;
        }

        if chars
            .get(idx + 1)
            .is_some_and(|next| !next.is_alphanumeric() && *next != '_')
        {
            output.push(ch);
            idx += 1;
            continue;
        }

        let prev = idx.checked_sub(1).and_then(|pos| chars.get(pos)).copied();
        if prev.is_some_and(|prev| prev.is_alphanumeric() || prev == '_' || prev == '.') {
            output.push(ch);
            idx += 1;
            continue;
        }

        let start = idx + 1;
        let mut end = start;
        while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
            end += 1;
        }

        if end == start {
            output.push(ch);
            idx += 1;
            continue;
        }

        let first = chars[start..end].iter().collect::<String>();
        if first == "sql" {
            output.push('@');
            idx += 1;
            continue;
        }

        if end < chars.len() && chars[end] == '(' {
            let argument_start = end + 1;
            let mut closing = argument_start;
            let mut depth = 1_usize;
            let mut argument_in_string = false;
            let mut argument_escaped = false;
            while closing < chars.len() {
                let argument_ch = chars[closing];
                if argument_in_string {
                    if argument_escaped {
                        argument_escaped = false;
                    } else if argument_ch == '\\' {
                        argument_escaped = true;
                    } else if argument_ch == '"' {
                        argument_in_string = false;
                    }
                } else if argument_ch == '"' {
                    argument_in_string = true;
                } else if argument_ch == '(' {
                    depth += 1;
                } else if argument_ch == ')' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                closing += 1;
            }
            if closing < chars.len() && depth == 0 {
                let argument = chars[argument_start..closing].iter().collect::<String>();
                if matches!(first.as_str(), "add" | "sub") {
                    if let Some((reference, amount)) = argument.trim().split_once(char::is_whitespace)
                    {
                        if let Some((table, column)) = reference.split_once('.') {
                            let valid_identifier = |value: &str| {
                                !value.is_empty()
                                    && value.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
                            };
                            if valid_identifier(table)
                                && valid_identifier(column)
                                && !amount.trim().is_empty()
                            {
                                let function = if first == "add" {
                                    "quantity-add"
                                } else {
                                    "quantity-subtract"
                                };
                                let expanded_amount =
                                    expand_script_reference_shorthand(amount.trim(), current_table);
                                output.push_str(&format!(
                                    r#"({function} "{table}" "{column}" {expanded_amount})"#
                                ));
                                idx = closing + 1;
                                continue;
                            }
                        }
                    }
                }
                let parts = argument.split_whitespace().collect::<Vec<_>>();
                let [reference, "via", anchor] = parts.as_slice() else {
                    output.push(ch);
                    idx += 1;
                    continue;
                };
                let reference = *reference;
                let anchor = *anchor;
                let valid_identifier = |value: &str| {
                    !value.is_empty() && value.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
                };
                if valid_identifier(anchor) {
                    match first.as_str() {
                        "count_rows" | "exists" if valid_identifier(reference) => {
                            let function = if first == "count_rows" {
                                "steel_related_count_rows"
                            } else {
                                "steel_related_exists"
                            };
                            output.push_str(&format!(r#"({function} "{reference}" "{anchor}")"#));
                            idx = closing + 1;
                            continue;
                        }
                        "sum" | "min" | "max" | "count" | "count_distinct" | "any" | "all" => {
                            if let Some((table, column)) = reference.split_once('.') {
                                if valid_identifier(table) && valid_identifier(column) {
                                    output.push_str(&format!(
                                        r#"(steel_related_aggregate "{}" "{}" "{}" "{}")"#,
                                        first, table, column, anchor
                                    ));
                                    idx = closing + 1;
                                    continue;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        let cursor = end;

        if cursor < chars.len() && chars[cursor] == '.' {
            let second_start = cursor + 1;
            let mut second_end = second_start;
            while second_end < chars.len()
                && (chars[second_end].is_alphanumeric() || chars[second_end] == '_')
            {
                second_end += 1;
            }

            if second_end > second_start {
                let column = chars[second_start..second_end].iter().collect::<String>();
                output.push_str(&format!(r#"(steel_get_column "{}" "{}")"#, first, column));
                idx = second_end;
                continue;
            }
        }

        output.push_str(&format!(
            r#"(steel_get_column "{}" "{}")"#,
            current_table, first
        ));
        idx = cursor;
    }

    output
}

impl ClientSteelContext {
    pub(crate) fn new(
        column_values: HashMap<(String, String), ScriptValue>,
        aggregate_values: HashMap<(String, String, String, String), ScriptValue>,
        present_variables: HashSet<String>,
        target_money_currency: Option<String>,
    ) -> Self {
        Self {
            column_values,
            aggregate_values,
            present_variables,
            target_money_currency,
        }
    }

    fn steel_get_column(&self, table: &str, column: &str) -> Result<SteelVal, SteelVal> {
        self.column_values
            .get(&(table.to_string(), column.to_string()))
            .cloned()
            .ok_or_else(|| {
                SteelVal::StringV(
                    format!("Script requested undeclared column '{table}.{column}'").into(),
                )
            })?
            .into_steel_value()
    }

    fn has_var(&self, var_name: &str) -> bool {
        self.present_variables.contains(var_name)
    }

    fn aggregate_value(
        &self,
        operation: &str,
        table: &str,
        column: &str,
        anchor: &str,
    ) -> Result<ScriptValue, String> {
        self.aggregate_values
            .get(&(
                operation.to_string(),
                table.to_string(),
                column.to_string(),
                anchor.to_string(),
            ))
            .cloned()
            .ok_or_else(|| {
                format!(
                    "Script requested undeclared aggregate '{}' on '{}' via '{}'",
                    operation, table, anchor
                )
            })
    }

    fn target_money_currency(&self) -> Option<&str> {
        self.target_money_currency.as_deref()
    }
}

impl ScriptValue {
    fn into_steel_value(self) -> Result<SteelVal, SteelVal> {
        match self {
            Self::Plain(value) => Ok(SteelVal::StringV(value.into())),
            Self::Money(value) => value
                .into_steelval()
                .map_err(|error| SteelVal::StringV(error.to_string().into())),
        }
    }
}

impl ClientSteelRuntime {
    fn new() -> Self {
        let context = Arc::new(RwLock::new(ClientSteelContext::default()));
        let mut vm = Engine::new();
        register_steel_functions(&mut vm, Arc::clone(&context));
        register_decimal_math_functions(&mut vm);
        register_money_functions(&mut vm);
        let baseline = vm.environment_offset();

        Self {
            vm,
            context,
            baseline,
        }
    }

    fn execute(
        &mut self,
        script: &str,
        current_table: &str,
        context: ClientSteelContext,
    ) -> Result<Option<String>, String> {
        let script = prepare_runtime_script(script, current_table);
        let target_money_currency = context.target_money_currency().map(str::to_string);

        self.reset_runtime_state();
        *write_context(&self.context) = context;

        let results = self.vm.compile_and_run_raw_program(script);

        self.reset_runtime_state();
        *write_context(&self.context) = ClientSteelContext::default();

        let results = results.map_err(|error| error.to_string())?;
        Ok(
            process_string_results(results, target_money_currency.as_deref())?
                .pop()
                .map(|value| value.trim().to_string()),
        )
    }

    fn reset_runtime_state(&mut self) {
        let _ = self.vm.rollback_to_checkpoint(self.baseline);
    }
}

fn shared_runtime() -> &'static Mutex<ClientSteelRuntime> {
    static CLIENT_STEEL_RUNTIME: OnceLock<Mutex<ClientSteelRuntime>> = OnceLock::new();

    CLIENT_STEEL_RUNTIME.get_or_init(|| Mutex::new(ClientSteelRuntime::new()))
}

fn read_context(
    context: &SharedClientSteelContext,
) -> std::sync::RwLockReadGuard<'_, ClientSteelContext> {
    match context.read() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn write_context(
    context: &SharedClientSteelContext,
) -> std::sync::RwLockWriteGuard<'_, ClientSteelContext> {
    match context.write() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn prepare_runtime_script(script: &str, current_table: &str) -> String {
    let script = expand_script_reference_shorthand(script, current_table);

    if script_needs_decimal_transform(&script) {
        return SteelDecimal::new().transform(&script);
    }

    script
}

fn register_steel_functions(vm: &mut Engine, context: SharedClientSteelContext) {
    vm.register_fn("steel_get_column", {
        let ctx = Arc::clone(&context);
        move |table: String, column: String| {
            read_context(&ctx)
                .steel_get_column(&table, &column)
                .map_err(|e| e.to_string())
        }
    });

    vm.register_fn("steel_related_aggregate", {
        let ctx = Arc::clone(&context);
        move |operation: String,
              table: String,
              column: String,
              anchor: String|
              -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            let value = context.aggregate_value(&operation, &table, &column, &anchor)?;
            if matches!(operation.as_str(), "any" | "all") {
                let ScriptValue::Plain(value) = value else {
                    return Err("Boolean aggregate unexpectedly returned money".to_string());
                };
                Ok(SteelVal::BoolV(matches!(
                    value.as_str(),
                    "true" | "t" | "1"
                )))
            } else {
                value.into_steel_value().map_err(|error| error.to_string())
            }
        }
    });
    vm.register_fn("steel_related_count_rows", {
        let ctx = Arc::clone(&context);
        move |table: String, anchor: String| -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            let value = context.aggregate_value("count_rows", &table, "", &anchor)?;
            value.into_steel_value().map_err(|error| error.to_string())
        }
    });
    vm.register_fn("steel_related_exists", {
        let ctx = Arc::clone(&context);
        move |table: String, anchor: String| -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            let value = context.aggregate_value("exists", &table, "", &anchor)?;
            let ScriptValue::Plain(value) = value else {
                return Err("Exists aggregate unexpectedly returned money".to_string());
            };
            Ok(SteelVal::BoolV(matches!(
                value.as_str(),
                "true" | "t" | "1"
            )))
        }
    });
    vm.register_fn(
        "quantity-add",
        |_table: String, _column: String, amount: SteelVal| amount,
    );
    vm.register_fn(
        "quantity-subtract",
        |_table: String, _column: String, amount: SteelVal| amount,
    );

    vm.register_fn("has-var?", {
        let ctx = Arc::clone(&context);
        move |var_name: String| read_context(&ctx).has_var(&var_name)
    });
}

fn register_decimal_math_functions(vm: &mut Engine) {
    FunctionRegistry::register_all(vm);
}

fn register_money_functions(vm: &mut Engine) {
    vm.register_type::<SteelMoney>("money?");
    vm.register_fn("money-new", money_new);
    vm.register_fn("money-add", money_add);
    vm.register_fn("money-sub", money_sub);
    vm.register_fn("money-mul", money_mul);
    vm.register_fn("money-div", money_div);
    vm.register_fn("money-abs", money_abs);
    vm.register_fn("money-amount", money_amount);
    vm.register_fn("money-eq", money_eq);
    vm.register_fn("money-gt", money_gt);
    vm.register_fn("money-gte", money_gte);
    vm.register_fn("money-lt", money_lt);
    vm.register_fn("money-lte", money_lte);
}

fn process_string_results(
    results: Vec<SteelVal>,
    target_money_currency: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut strings = Vec::new();
    for result in results {
        let value = if let Some(expected_currency) = target_money_currency {
            let money = SteelMoney::from_steelval(&result)
                .map_err(|_| format!("Money target requires a money result, got {result:?}"))?;
            if money.currency_code() != expected_currency {
                return Err(format!(
                    "Money target uses {}, but script returned {}",
                    expected_currency,
                    money.currency_code()
                ));
            }
            money.amount().to_string()
        } else {
            match result {
                SteelVal::StringV(s) => s.to_string(),
                SteelVal::NumV(n) => n.to_string(),
                SteelVal::IntV(i) => i.to_string(),
                SteelVal::BoolV(b) => b.to_string(),
                value => return Err(format!("Unsupported Steel script result: {value:?}")),
            }
        };
        strings.push(value);
    }
    Ok(strings)
}

fn script_needs_decimal_transform(script: &str) -> bool {
    if script.contains('$') {
        return true;
    }

    let Ok(pattern) = Regex::new(
        r"\(\s*(?:\+|-|\*|/|\^|\*\*|pow|sqrt|ln|log10?|exp|sin|cos|tan|>|<|=|>=|<=|abs|min|max|round)(?:\s|\))",
    ) else {
        return false;
    };

    pattern.is_match(script)
}

pub(crate) fn normalize_data_type(data_type: &str) -> String {
    data_type
        .to_uppercase()
        .split('(')
        .next()
        .unwrap_or(data_type)
        .trim()
        .to_string()
}

pub(crate) fn is_prohibited_type(data_type: &str) -> bool {
    let normalized_type = normalize_data_type(data_type);
    PROHIBITED_TYPES
        .iter()
        .any(|prohibited| normalized_type.starts_with(prohibited))
}

pub(crate) fn script_value(
    value: &str,
    field_type: Option<&str>,
    base_currency: Option<&str>,
) -> Result<ScriptValue, String> {
    if field_type.is_some_and(|field_type| normalize_data_type(field_type) == "MONEY") {
        let currency =
            base_currency.ok_or_else(|| "Money script input has no base currency".to_string())?;
        let amount = Decimal::from_str(value)
            .map_err(|_| format!("Invalid stored money amount: {value}"))?;
        return SteelMoney::new(amount, currency).map(ScriptValue::Money);
    }

    let value = match field_type.map(normalize_data_type).as_deref() {
        Some("BOOLEAN" | "BOOL") => match value.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" | "yes" | "on" => "#true".to_string(),
            "false" | "f" | "0" | "no" | "off" => "#false".to_string(),
            _ => value.to_string(),
        },
        _ => value.to_string(),
    };
    Ok(ScriptValue::Plain(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(
        column_values: HashMap<(String, String), ScriptValue>,
        aggregate_values: HashMap<(String, String, String, String), ScriptValue>,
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
                        "sum".to_string(),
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
                        "sum".to_string(),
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
