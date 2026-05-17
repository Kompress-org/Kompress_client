use regex::Regex;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Once, OnceLock, RwLock};
use steel::rvals::SteelVal;
use steel::steel_vm::engine::{Engine, GlobalCheckpoint};
use steel::steel_vm::register_fn::RegisterFn;
use steel_decimal::registry::FunctionRegistry;
use steel_decimal::SteelDecimal;

const PROHIBITED_TYPES: &[&str] = &["BIGINT", "DATE", "TIMESTAMPTZ"];
type SharedClientSteelContext = Arc<RwLock<ClientSteelContext>>;

#[derive(Debug, Clone, Default)]
struct ClientSteelContext {
    current_table: String,
    row_data: HashMap<String, String>,
    related_row_cache: HashMap<String, HashMap<String, String>>,
    table_column_types: HashMap<String, HashMap<String, String>>,
}

struct ClientSteelRuntime {
    vm: Engine,
    context: SharedClientSteelContext,
    baseline: GlobalCheckpoint,
}

pub fn related_row_cache_key(table: &str, id: i64) -> String {
    format!("{table}:{id}")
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
) -> Option<String> {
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
    )
}

pub fn expand_script_reference_shorthand(script: &str, current_table: &str) -> String {
    fn parse_index_expression(
        chars: &[char],
        cursor: usize,
        current_table: &str,
    ) -> Option<(String, usize)> {
        if chars.get(cursor) != Some(&'[') {
            return None;
        }

        let mut index_start = cursor + 1;
        let mut has_at_prefix = false;
        if chars.get(index_start) == Some(&'@') {
            has_at_prefix = true;
            index_start += 1;
        }

        let mut index_end = index_start;
        while index_end < chars.len() && chars[index_end].is_ascii_digit() {
            index_end += 1;
        }

        if !has_at_prefix
            && index_end > index_start
            && chars.get(index_end) == Some(&']')
        {
            let index = chars[index_start..index_end].iter().collect::<String>();
            return Some((index, index_end + 1));
        }

        index_end = index_start;
        while index_end < chars.len()
            && (chars[index_end].is_alphanumeric() || chars[index_end] == '_')
        {
            index_end += 1;
        }

        if index_end > index_start && chars.get(index_end) == Some(&']') {
            let column = chars[index_start..index_end].iter().collect::<String>();
            let expression = format!(
                r#"(string->number (steel_get_column "{}" "{}"))"#,
                current_table, column
            );
            return Some((expression, index_end + 1));
        }

        None
    }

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
        let mut first_index = None;
        let mut cursor = end;

        if let Some((index, next_cursor)) =
            parse_index_expression(&chars, cursor, current_table)
        {
            first_index = Some(index);
            cursor = next_cursor;
        }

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
                let mut second_index = None;
                let mut final_cursor = second_end;

                if let Some((index, next_cursor)) =
                    parse_index_expression(&chars, final_cursor, current_table)
                {
                    second_index = Some(index);
                    final_cursor = next_cursor;
                }

                if let Some(index) = first_index.or(second_index) {
                    output.push_str(&format!(
                        r#"(steel_get_column_with_index "{}" {} "{}")"#,
                        first, index, column
                    ));
                } else {
                    output.push_str(&format!(r#"(steel_get_column "{}" "{}")"#, first, column));
                }
                idx = final_cursor;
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

    fn steel_get_column(&self, table: &str, column: &str) -> Result<SteelVal, SteelVal> {
        let column_type = self
            .validate_column_type(table, column)
            .ok_or_else(|| SteelVal::StringV("Column access not available".into()))?;

        if table == self.current_table {
            let value = self.row_data.get(column).cloned().unwrap_or_default();
            return Ok(SteelVal::StringV(
                self.convert_value_to_steel_format(&value, Some(column_type))
                    .into(),
            ));
        }

        let fk_key = format!("{}_id", table);
        let id = self
            .row_data
            .get(&fk_key)
            .and_then(|value| value.parse::<i64>().ok())
            .ok_or_else(|| SteelVal::StringV("Foreign key not available".into()))?;

        self.lookup_related_value(table, id, column, Some(column_type))
    }

    fn steel_get_column_with_index(
        &self,
        table: &str,
        index: i64,
        column: &str,
    ) -> Result<SteelVal, SteelVal> {
        let column_type = self
            .validate_column_type(table, column)
            .ok_or_else(|| SteelVal::StringV("Column access not available".into()))?;

        if table == self.current_table {
            let value = self.row_data.get(column).cloned().unwrap_or_default();
            let parts = value.split(',').map(str::trim).collect::<Vec<_>>();
            let selected = parts.get(index as usize).copied().unwrap_or_default();
            return Ok(SteelVal::StringV(
                self.convert_value_to_steel_format(selected, Some(column_type))
                    .into(),
            ));
        }

        self.lookup_related_value(table, index, column, Some(column_type))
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
            .unwrap_or_default();

        Ok(SteelVal::StringV(
            self.convert_value_to_steel_format(&value, column_type)
                .into(),
        ))
    }

    fn get_var(&self, var_name: &str) -> Result<String, String> {
        self.row_data
            .get(var_name)
            .cloned()
            .ok_or_else(|| format!("Variable '{var_name}' not found"))
    }

    fn has_var(&self, var_name: &str) -> bool {
        self.row_data.contains_key(var_name)
    }
}

impl ClientSteelRuntime {
    fn new() -> Self {
        let context = Arc::new(RwLock::new(ClientSteelContext::default()));
        let mut vm = Engine::new();
        register_steel_functions(&mut vm, Arc::clone(&context));
        register_decimal_math_functions(&mut vm);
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
    ) -> Option<String> {
        let script = prepare_runtime_script(script, current_table, &row_data);
        let script = wrap_script_with_bindings(&script, &row_data);

        self.reset_runtime_state();
        {
            let mut context = write_context(&self.context);
            *context = ClientSteelContext {
                current_table: current_table.to_string(),
                row_data,
                related_row_cache,
                table_column_types,
            };
        }

        let results = self.vm.compile_and_run_raw_program(script).ok();

        self.reset_runtime_state();
        *write_context(&self.context) = ClientSteelContext::default();

        let results = results?;
        process_string_results(results)
            .and_then(|mut strings| strings.pop())
            .map(|value| value.trim().to_string())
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
    row_data: &HashMap<String, String>,
) -> String {
    let script = expand_script_reference_shorthand(script, current_table);

    if script_needs_decimal_transform(&script) {
        let transformed_script = SteelDecimal::new().transform(&script);
        return auto_promote_with_index(&transformed_script, current_table, row_data);
    }

    auto_promote_with_index(&script, current_table, row_data)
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

    vm.register_fn("steel_get_column_with_index", {
        let ctx = Arc::clone(&context);
        move |table: String, index: i64, column: String| {
            read_context(&ctx)
                .steel_get_column_with_index(&table, index, &column)
                .map_err(|e| e.to_string())
        }
    });

    vm.register_fn("get-var", {
        let ctx = Arc::clone(&context);
        move |var_name: String| read_context(&ctx).get_var(&var_name)
    });

    vm.register_fn("has-var?", {
        let ctx = Arc::clone(&context);
        move |var_name: String| read_context(&ctx).has_var(&var_name)
    });

    vm.register_fn("steel_query_sql", |_query: String| {
        Err::<SteelVal, String>("steel_query_sql is not supported in client-side preview".into())
    });
}

fn register_decimal_math_functions(vm: &mut Engine) {
    FunctionRegistry::register_all(vm);
}

fn process_string_results(results: Vec<SteelVal>) -> Option<Vec<String>> {
    let mut strings = Vec::new();
    for result in results {
        let value = match result {
            SteelVal::StringV(s) => s.to_string(),
            SteelVal::NumV(n) => n.to_string(),
            SteelVal::IntV(i) => i.to_string(),
            SteelVal::BoolV(b) => b.to_string(),
            _ => return None,
        };
        strings.push(value);
    }
    Some(strings)
}

fn wrap_script_with_bindings(script: &str, row_data: &HashMap<String, String>) -> String {
    if row_data.is_empty() {
        return script.to_string();
    }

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

fn auto_promote_with_index(
    script: &str,
    current_table: &str,
    row_data: &HashMap<String, String>,
) -> String {
    let Ok(column_pattern) = Regex::new(r#"\(\s*steel_get_column\s+"([^"]+)"\s+"([^"]+)"\s*\)"#)
    else {
        return script.to_string();
    };

    column_pattern
        .replace_all(script, |caps: &regex::Captures| {
            let table = caps.get(1).map(|m| m.as_str()).unwrap_or_default();
            let column = caps.get(2).map(|m| m.as_str()).unwrap_or_default();

            if table != current_table {
                let fk_key = format!("{}_id", table);
                if let Some(id_str) = row_data.get(&fk_key) {
                    if let Ok(id) = id_str.parse::<i64>() {
                        return format!(
                            r#"(steel_get_column_with_index "{}" {} "{}")"#,
                            table, id, column
                        );
                    }
                }
            }

            caps[0].to_string()
        })
        .into_owned()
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
    fn expands_indexed_cross_table_reference_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand("@products[2].sku", "invoice"),
            r#"(steel_get_column_with_index "products" 2 "sku")"#
        );
        assert_eq!(
            expand_script_reference_shorthand("@products.sku[2]", "invoice"),
            r#"(steel_get_column_with_index "products" 2 "sku")"#
        );
    }

    #[test]
    fn expands_via_column_cross_table_reference_shorthand() {
        assert_eq!(
            expand_script_reference_shorthand("@products.sku[@product_lookup_id]", "invoice"),
            r#"(steel_get_column_with_index "products" (string->number (steel_get_column "invoice" "product_lookup_id")) "sku")"#
        );
        assert_eq!(
            expand_script_reference_shorthand("@products[product_lookup_id].sku", "invoice"),
            r#"(steel_get_column_with_index "products" (string->number (steel_get_column "invoice" "product_lookup_id")) "sku")"#
        );
    }

    #[test]
    fn executes_via_column_cross_table_reference_shorthand() {
        let result = execute_client_script(
            "@products.price[@product_lookup_id]",
            "invoice",
            HashMap::from([("product_lookup_id".to_string(), "5".to_string())]),
            HashMap::from([(
                related_row_cache_key("products", 5),
                HashMap::from([("price".to_string(), "12".to_string())]),
            )]),
            HashMap::from([
                (
                    "invoice".to_string(),
                    HashMap::from([("product_lookup_id".to_string(), "integer".to_string())]),
                ),
                (
                    "products".to_string(),
                    HashMap::from([("price".to_string(), "integer".to_string())]),
                ),
            ]),
        );

        assert_eq!(result.as_deref(), Some("12"));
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

        assert_eq!(first.as_deref(), Some("bar"));
        assert_eq!(second, None);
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

        assert_eq!(first.as_deref(), Some("x"));
        assert_eq!(second, None);
    }
}
