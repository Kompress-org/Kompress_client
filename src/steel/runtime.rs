use regex::Regex;
use std::collections::HashMap;
use steel::rvals::SteelVal;
use steel::steel_vm::engine::Engine;
use steel::steel_vm::register_fn::RegisterFn;
use steel_decimal::registry::FunctionRegistry;
use steel_decimal::SteelDecimal;

const PROHIBITED_TYPES: &[&str] = &["BIGINT", "DATE", "TIMESTAMPTZ"];

#[derive(Debug, Clone, Default)]
struct ClientSteelContext {
    current_table: String,
    row_data: HashMap<String, String>,
    related_row_cache: HashMap<String, HashMap<String, String>>,
    table_column_types: HashMap<String, HashMap<String, String>>,
}

pub fn related_row_cache_key(table: &str, id: i64) -> String {
    format!("{table}:{id}")
}

pub fn execute_client_script(
    script: &str,
    current_table: &str,
    row_data: HashMap<String, String>,
    related_row_cache: HashMap<String, HashMap<String, String>>,
    table_column_types: HashMap<String, HashMap<String, String>>,
) -> Option<String> {
    let mut vm = Engine::new();
    let script = prepare_runtime_script(script, current_table, &row_data);

    let context = ClientSteelContext {
        current_table: current_table.to_string(),
        row_data,
        related_row_cache,
        table_column_types,
    };

    register_steel_functions(&mut vm, context.clone());
    register_decimal_math_functions(&mut vm);

    let mut define_script = String::new();
    for (key, value) in &context.row_data {
        define_script.push_str(&format!("(define {} \"{}\")\n", key, value));
    }

    if !define_script.is_empty() && vm.compile_and_run_raw_program(define_script).is_err() {
        return None;
    }

    FunctionRegistry::register_variables(&mut vm, context.row_data.clone());

    let results = vm.compile_and_run_raw_program(script).ok()?;
    process_string_results(results)
        .and_then(|mut strings| strings.pop())
        .map(|value| value.trim().to_string())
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
}

fn prepare_runtime_script(
    script: &str,
    current_table: &str,
    row_data: &HashMap<String, String>,
) -> String {
    if script_needs_decimal_transform(script) {
        let transformed_script = SteelDecimal::new().transform(script);
        return auto_promote_with_index(&transformed_script, current_table, row_data);
    }

    auto_promote_with_index(script, current_table, row_data)
}

fn register_steel_functions(vm: &mut Engine, context: ClientSteelContext) {
    vm.register_fn("steel_get_column", {
        let ctx = context.clone();
        move |table: String, column: String| {
            ctx.steel_get_column(&table, &column)
                .map_err(|e| e.to_string())
        }
    });

    vm.register_fn("steel_get_column_with_index", {
        let ctx = context.clone();
        move |table: String, index: i64, column: String| {
            ctx.steel_get_column_with_index(&table, index, &column)
                .map_err(|e| e.to_string())
        }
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
