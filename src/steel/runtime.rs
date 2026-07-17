use regex::Regex;
use rust_decimal::Decimal;
use std::str::FromStr;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Once, OnceLock, RwLock};
use steel::rvals::{FromSteelVal, IntoSteelVal, SteelVal};
use steel::steel_vm::engine::{Engine, GlobalCheckpoint};
use steel::steel_vm::register_fn::RegisterFn;
use steel_decimal::SteelDecimal;
use steel_decimal::registry::FunctionRegistry;

use super::money::{
    money_abs, money_add, money_amount, money_div, money_eq, money_gt, money_gte, money_lt,
    money_lte, money_mul, money_new, money_sub, SteelMoney,
};

const PROHIBITED_TYPES: &[&str] = &["BIGINT", "DATE", "TIMESTAMPTZ"];
type SharedClientSteelContext = Arc<RwLock<ClientSteelContext>>;

#[derive(Debug, Clone, Default)]
struct ClientSteelContext {
    current_table: String,
    row_data: HashMap<String, String>,
    related_row_cache: HashMap<String, HashMap<String, String>>,
    table_column_types: HashMap<String, HashMap<String, String>>,
    table_base_currencies: HashMap<String, String>,
}

struct ClientSteelRuntime {
    vm: Engine,
    context: SharedClientSteelContext,
    baseline: GlobalCheckpoint,
}

pub fn related_row_cache_key(table: &str, id: i64) -> String {
    format!("{table}:{id}")
}

pub fn aggregate_cache_key(operation: &str, table: &str, column: &str, anchor: &str) -> String {
    format!("aggregate:{operation}:{table}:{column}:{anchor}")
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

pub fn execute_client_script(
    script: &str,
    current_table: &str,
    row_data: HashMap<String, String>,
    related_row_cache: HashMap<String, HashMap<String, String>>,
    table_column_types: HashMap<String, HashMap<String, String>>,
) -> Result<Option<String>, String> {
    execute_client_script_typed(
        script,
        current_table,
        row_data,
        related_row_cache,
        table_column_types,
        HashMap::new(),
        "",
    )
}

pub fn execute_client_script_typed(
    script: &str,
    current_table: &str,
    row_data: HashMap<String, String>,
    related_row_cache: HashMap<String, HashMap<String, String>>,
    table_column_types: HashMap<String, HashMap<String, String>>,
    table_base_currencies: HashMap<String, String>,
    target_column_type: &str,
) -> Result<Option<String>, String> {
    let runtime = shared_runtime();
    let mut runtime = match runtime.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    runtime.execute(
        script,
        current_table,
        row_data,
        related_row_cache,
        table_column_types,
        table_base_currencies,
        target_column_type,
    )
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
            while closing < chars.len() && chars[closing] != ')' {
                closing += 1;
            }
            if closing < chars.len() && chars[closing] == ')' {
                let argument = chars[argument_start..closing]
                    .iter()
                    .collect::<String>();
                let parts = argument.split_whitespace().collect::<Vec<_>>();
                let [reference, "via", anchor] = parts.as_slice() else {
                    output.push(ch);
                    idx += 1;
                    continue;
                };
                let reference = *reference;
                let anchor = *anchor;
                let valid_identifier = |value: &str| {
                    !value.is_empty()
                        && value
                            .chars()
                            .all(|ch| ch.is_alphanumeric() || ch == '_')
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
    fn get_column_type(&self, table_name: &str, column_name: &str) -> Option<&str> {
        self.table_column_types
            .get(table_name)
            .and_then(|columns| columns.get(column_name))
            .map(|ty| ty.as_str())
    }

    fn convert_value_to_steel_format(&self, value: &str, column_type: Option<&str>) -> String {
        let Some(column_type) = column_type else {
            return value.to_string();
        };

        match normalize_data_type(column_type).as_str() {
            "BOOLEAN" | "BOOL" => match value.to_lowercase().as_str() {
                "true" | "t" | "1" | "yes" | "on" => "#true".to_string(),
                "false" | "f" | "0" | "no" | "off" => "#false".to_string(),
                _ => value.to_string(),
            },
            _ => value.to_string(),
        }
    }

    fn validate_column_type(&self, table_name: &str, column_name: &str) -> Option<&str> {
        let column_type = self.get_column_type(table_name, column_name)?;
        if is_prohibited_type(column_type) {
            return None;
        }
        Some(column_type)
    }

    fn value_to_steel(
        &self,
        table: &str,
        value: String,
        column_type: Option<&str>,
    ) -> Result<SteelVal, SteelVal> {
        if column_type.is_some_and(|column_type| normalize_data_type(column_type) == "MONEY") {
            let currency = self.table_base_currencies.get(table).ok_or_else(|| {
                SteelVal::StringV(format!("Money table '{}' has no base currency", table).into())
            })?;
            let amount = Decimal::from_str(&value).map_err(|_| {
                SteelVal::StringV(format!("Invalid money amount: {}", value).into())
            })?;
            return SteelMoney::new(amount, currency)
                .and_then(|money| money.into_steelval().map_err(|error| error.to_string()))
                .map_err(|error| SteelVal::StringV(error.into()));
        }

        Ok(SteelVal::StringV(
            self.convert_value_to_steel_format(&value, column_type)
                .into(),
        ))
    }

    fn steel_get_column(&self, table: &str, column: &str) -> Result<SteelVal, SteelVal> {
        if table == self.current_table {
            let column_type = self.validate_column_type(table, column);
            return self
                .row_data
                .get(column)
                .cloned()
                .ok_or_else(|| SteelVal::StringV(format!("Column {column} not found").into()))
                .and_then(|value| self.value_to_steel(table, value, column_type))
        }

        let column_type = self
            .validate_column_type(table, column)
            .ok_or_else(|| SteelVal::StringV("Column access not available".into()))?;

        let fk_key = format!("{}_id", table);
        let id = self
            .row_data
            .get(&fk_key)
            .and_then(|value| value.parse::<i64>().ok())
            .ok_or_else(|| SteelVal::StringV("Foreign key not available".into()))?;

        self.lookup_related_value(table, id, column, Some(column_type))
    }

    fn lookup_related_value(
        &self,
        table: &str,
        id: i64,
        column: &str,
        column_type: Option<&str>,
    ) -> Result<SteelVal, SteelVal> {
        let cache_key = related_row_cache_key(table, id);
        let value = self
            .related_row_cache
            .get(&cache_key)
            .and_then(|row| row.get(column))
            .cloned()
            .ok_or_else(|| {
                SteelVal::StringV(
                    format!("Related value is not hydrated: {table}.{column} for row {id}")
                        .into(),
                )
            })?;

        self.value_to_steel(table, value, column_type)
    }

    fn has_var(&self, var_name: &str) -> bool {
        self.row_data.contains_key(var_name)
    }

    fn aggregate_value(
        &self,
        operation: &str,
        table: &str,
        column: &str,
        anchor: &str,
    ) -> Result<&str, String> {
        self.related_row_cache
            .get(&aggregate_cache_key(operation, table, column, anchor))
            .and_then(|entry| entry.get("value"))
            .map(String::as_str)
            .ok_or_else(|| {
                format!(
                    "Aggregate value is not hydrated: {}({}.{} via {})",
                    operation, table, column, anchor
                )
            })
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
        row_data: HashMap<String, String>,
        related_row_cache: HashMap<String, HashMap<String, String>>,
        table_column_types: HashMap<String, HashMap<String, String>>,
        table_base_currencies: HashMap<String, String>,
        target_column_type: &str,
    ) -> Result<Option<String>, String> {
        let script = prepare_runtime_script(script, current_table);
        let script = wrap_script_with_bindings(&script, &row_data);

        self.reset_runtime_state();
        {
            let mut context = write_context(&self.context);
            *context = ClientSteelContext {
                current_table: current_table.to_string(),
                row_data,
                related_row_cache,
                table_column_types,
                table_base_currencies: table_base_currencies.clone(),
            };
        }

        let results = self.vm.compile_and_run_raw_program(script);

        self.reset_runtime_state();
        *write_context(&self.context) = ClientSteelContext::default();

        let results = results.map_err(|error| error.to_string())?;
        let target_money_currency = if normalize_data_type(target_column_type) == "MONEY" {
            Some(
                table_base_currencies
                    .get(current_table)
                    .ok_or_else(|| "Money target table has no base currency".to_string())?
                    .as_str(),
            )
        } else {
            None
        };
        Ok(process_string_results(results, target_money_currency)?
            .pop()
            .map(|value| value.trim().to_string()))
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

fn prepare_runtime_script(
    script: &str,
    current_table: &str,
) -> String {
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

    vm.register_fn(
        "steel_related_aggregate",
        {
            let ctx = Arc::clone(&context);
            move |operation: String, table: String, column: String, anchor: String| -> Result<SteelVal, String> {
                let context = read_context(&ctx);
                let value = context.aggregate_value(&operation, &table, &column, &anchor)?;
                if value.is_empty() {
                    Ok(SteelVal::StringV(String::new().into()))
                } else if matches!(operation.as_str(), "any" | "all") {
                    Ok(SteelVal::BoolV(matches!(value, "true" | "t" | "1")))
                } else {
                    let column_type = context.get_column_type(&table, &column);
                    context.value_to_steel(&table, value.to_string(), column_type)
                        .map_err(|error| error.to_string())
                }
            }
        },
    );
    vm.register_fn(
        "steel_related_count_rows",
        {
            let ctx = Arc::clone(&context);
            move |table: String, anchor: String| -> Result<SteelVal, String> {
                let context = read_context(&ctx);
                let value = context.aggregate_value("count_rows", &table, "", &anchor)?;
                Ok(SteelVal::StringV(value.to_string().into()))
            }
        },
    );
    vm.register_fn(
        "steel_related_exists",
        {
            let ctx = Arc::clone(&context);
            move |table: String, anchor: String| -> Result<SteelVal, String> {
                let context = read_context(&ctx);
                let value = context.aggregate_value("exists", &table, "", &anchor)?;
                Ok(SteelVal::BoolV(matches!(value, "true" | "t" | "1")))
            }
        },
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

fn wrap_script_with_bindings(script: &str, row_data: &HashMap<String, String>) -> String {
    let bindings = row_data
        .iter()
        .map(|(key, value)| format!(r#"({key} "{}")"#, escape_steel_string(value)))
        .collect::<Vec<_>>()
        .join(" ");

    format!("(let ({bindings}) {script})")
}

fn escape_steel_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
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

fn normalize_data_type(data_type: &str) -> String {
    data_type
        .to_uppercase()
        .split('(')
        .next()
        .unwrap_or(data_type)
        .trim()
        .to_string()
}

fn is_prohibited_type(data_type: &str) -> bool {
    let normalized_type = normalize_data_type(data_type);
    PROHIBITED_TYPES
        .iter()
        .any(|prohibited| normalized_type.starts_with(prohibited))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(expand_script_reference_shorthand("@sum(c.amount)", "b"), "@sum(c.amount)");
    }

    #[test]
    fn does_not_expand_aggregate_text_inside_strings() {
        assert_eq!(
            expand_script_reference_shorthand(r#""@sum(c.amount)""#, "b"),
            r#""@sum(c.amount)""#
        );
    }

    #[test]
    fn executes_related_aggregate_from_hydrated_cache() {
        let cache_key = aggregate_cache_key("sum", "d", "amount", "m");
        let result = execute_client_script(
            "(+ @sum(d.amount via m) @fee)",
            "b",
            HashMap::from([("fee".to_string(), "4".to_string())]),
            HashMap::from([(
                cache_key,
                HashMap::from([("value".to_string(), "6".to_string())]),
            )]),
            HashMap::new(),
        );

        assert_eq!(result.expect("script should execute").as_deref(), Some("10"));
    }

    #[test]
    fn preserves_empty_aggregate_as_no_value() {
        let cache_key = aggregate_cache_key("sum", "d", "amount", "m");
        let result = execute_client_script(
            "@sum(d.amount via m)",
            "b",
            HashMap::new(),
            HashMap::from([(
                cache_key,
                HashMap::from([("value".to_string(), String::new())]),
            )]),
            HashMap::new(),
        );

        assert_eq!(result.expect("script should execute").as_deref(), Some(""));
    }

    #[test]
    fn row_bindings_do_not_leak_between_runs() {
        let first = execute_client_script(
            "foo",
            "invoice",
            HashMap::from([("foo".to_string(), "bar".to_string())]),
            HashMap::new(),
            HashMap::new(),
        );
        let second = execute_client_script(
            "foo",
            "invoice",
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
        );

        assert_eq!(first.expect("script should execute").as_deref(), Some("bar"));
        assert!(second.is_err());
    }

    #[test]
    fn script_globals_do_not_leak_between_runs() {
        let first = execute_client_script(
            r#"(begin (define leaked "x") leaked)"#,
            "invoice",
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
        );
        let second = execute_client_script(
            "leaked",
            "invoice",
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
        );

        assert_eq!(first.expect("script should execute").as_deref(), Some("x"));
        assert!(second.is_err());
    }

    #[test]
    fn money_uses_explicit_operations_and_preserves_currency() {
        let result = execute_client_script_typed(
            r#"(money-mul (steel_get_column "invoice" "price") (+ "1" "1.5"))"#,
            "invoice",
            HashMap::from([("price".to_string(), "10".to_string())]),
            HashMap::new(),
            HashMap::from([(
                "invoice".to_string(),
                HashMap::from([("price".to_string(), "money".to_string())]),
            )]),
            HashMap::from([("invoice".to_string(), "EUR".to_string())]),
            "money",
        )
        .expect("money script should execute");

        assert_eq!(result.as_deref(), Some("25.0"));
    }

    #[test]
    fn decimal_arithmetic_cannot_consume_money() {
        let result = execute_client_script_typed(
            r#"(+ (steel_get_column "invoice" "price") "1")"#,
            "invoice",
            HashMap::from([("price".to_string(), "10".to_string())]),
            HashMap::new(),
            HashMap::from([(
                "invoice".to_string(),
                HashMap::from([("price".to_string(), "money".to_string())]),
            )]),
            HashMap::from([("invoice".to_string(), "EUR".to_string())]),
            "money",
        );

        assert!(result.is_err());
    }

    #[test]
    fn money_amount_can_feed_decimal_arithmetic() {
        let result = execute_client_script_typed(
            r#"(+ (money-amount (steel_get_column "invoice" "price") "EUR") "2.5")"#,
            "invoice",
            HashMap::from([("price".to_string(), "10".to_string())]),
            HashMap::new(),
            HashMap::from([(
                "invoice".to_string(),
                HashMap::from([("price".to_string(), "money".to_string())]),
            )]),
            HashMap::from([("invoice".to_string(), "EUR".to_string())]),
            "decimal(10,2)",
        )
        .expect("money amount should feed decimal arithmetic");

        assert_eq!(result.as_deref(), Some("12.5"));
    }

    #[test]
    fn money_amount_rejects_unexpected_currency() {
        let result = execute_client_script_typed(
            r#"(money-amount (steel_get_column "invoice" "price") "USD")"#,
            "invoice",
            HashMap::from([("price".to_string(), "10".to_string())]),
            HashMap::new(),
            HashMap::from([(
                "invoice".to_string(),
                HashMap::from([("price".to_string(), "money".to_string())]),
            )]),
            HashMap::from([("invoice".to_string(), "EUR".to_string())]),
            "decimal(10,2)",
        );

        assert!(result.is_err());
    }

}
