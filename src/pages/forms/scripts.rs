use crate::pages::forms::FormState;
use crate::services::grpc_client::GrpcClient;
use anyhow::Result;
use canvas::computed::{ComputedContext, ComputedProvider};
use common::proto::komp_ac::table_script::{
    GetTableScriptsResponse, ScriptDependency as PbScriptDependency, StoredTableScript,
};
use regex::Regex;
use steel::rvals::SteelVal;
use steel::steel_vm::engine::Engine;
use steel::steel_vm::register_fn::RegisterFn;
use steel_decimal::SteelDecimal;
use steel_decimal::registry::FunctionRegistry;
use std::collections::{HashMap, HashSet};

const PROHIBITED_TYPES: &[&str] = &["BIGINT", "DATE", "TIMESTAMPTZ"];

#[derive(Debug, Clone)]
pub struct FormTableScript {
    pub id: i64,
    pub target_column: String,
    pub target_column_type: String,
    pub script: String,
    pub description: String,
    pub dependencies: Vec<FormScriptDependency>,
    pub client_evaluable: bool,
}

#[derive(Debug, Clone)]
pub struct FormScriptDependency {
    pub target_table: String,
    pub kind: FormScriptDependencyKind,
}

#[derive(Debug, Clone)]
pub enum FormScriptDependencyKind {
    ColumnAccess { column: String },
    IndexedAccess { column: String, index: i64 },
    SqlQuery { query_fragment: String },
}

#[derive(Debug, Clone)]
pub struct AsyncComputedFieldUpdate {
    pub path: String,
    pub version: u64,
    pub values: Vec<(usize, String)>,
    pub related_row_cache: Option<HashMap<String, HashMap<String, String>>>,
    pub table_column_types: Option<HashMap<String, HashMap<String, String>>>,
    pub register_computed_fields: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FormComputedProvider {
    current_table: String,
    field_index_by_key: HashMap<String, usize>,
    scripts_by_target_index: HashMap<usize, FormTableScript>,
    related_row_cache: HashMap<String, HashMap<String, String>>,
    table_column_types: HashMap<String, HashMap<String, String>>,
}

#[derive(Debug, Clone, Default)]
struct ClientSteelContext {
    current_table: String,
    row_data: HashMap<String, String>,
    related_row_cache: HashMap<String, HashMap<String, String>>,
    table_column_types: HashMap<String, HashMap<String, String>>,
}

pub fn form_scripts_from_response(value: GetTableScriptsResponse) -> Vec<FormTableScript> {
    value.scripts.into_iter().map(FormTableScript::from).collect()
}

impl From<StoredTableScript> for FormTableScript {
    fn from(value: StoredTableScript) -> Self {
        let dependencies: Vec<FormScriptDependency> =
            value.dependencies.into_iter().map(FormScriptDependency::from).collect();
        let client_evaluable = dependencies
            .iter()
            .all(|dep| !matches!(dep.kind, FormScriptDependencyKind::SqlQuery { .. }));

        Self {
            id: value.id,
            target_column: value.target_column,
            target_column_type: value.target_column_type,
            script: value.script,
            description: value.description,
            dependencies,
            client_evaluable,
        }
    }
}

impl From<PbScriptDependency> for FormScriptDependency {
    fn from(value: PbScriptDependency) -> Self {
        let kind = match value.dependency_type.as_str() {
            "indexed_access" => FormScriptDependencyKind::IndexedAccess {
                column: value.column,
                index: value.index,
            },
            "sql_query" => FormScriptDependencyKind::SqlQuery {
                query_fragment: value.query_fragment,
            },
            _ => FormScriptDependencyKind::ColumnAccess {
                column: value.column,
            },
        };

        Self {
            target_table: value.target_table,
            kind,
        }
    }
}

impl FormComputedProvider {
    pub fn from_form_state(form_state: &FormState) -> Self {
        let field_index_by_key = form_state
            .fields
            .iter()
            .enumerate()
            .map(|(idx, field)| (field.data_key.clone(), idx))
            .collect::<HashMap<_, _>>();

        let scripts_by_target_index = form_state
            .table_scripts
            .iter()
            .filter(|script| script.client_evaluable)
            .filter_map(|script| {
                field_index_by_key
                    .get(&script.target_column)
                    .copied()
                    .map(|idx| (idx, script.clone()))
            })
            .collect::<HashMap<_, _>>();

        Self {
            current_table: form_state.table_name.clone(),
            field_index_by_key,
            scripts_by_target_index,
            related_row_cache: form_state.related_row_cache.clone(),
            table_column_types: form_state.table_column_types.clone(),
        }
    }
}

impl ComputedProvider for FormComputedProvider {
    fn compute_field(&mut self, context: ComputedContext) -> String {
        let Some(script) = self.scripts_by_target_index.get(&context.target_field) else {
            return String::new();
        };

        let row_data = self
            .field_index_by_key
            .iter()
            .filter_map(|(key, index)| {
                context
                    .field_values
                    .get(*index)
                    .map(|value| (key.clone(), (*value).to_string()))
            })
            .collect::<HashMap<_, _>>();

        execute_client_script(
            &script.script,
            &self.current_table,
            row_data,
            self.related_row_cache.clone(),
            self.table_column_types.clone(),
        )
        .unwrap_or_default()
    }

    fn handles_field(&self, field_index: usize) -> bool {
        self.scripts_by_target_index.contains_key(&field_index)
    }

    fn field_dependencies(&self, field_index: usize) -> Vec<usize> {
        let Some(script) = self.scripts_by_target_index.get(&field_index) else {
            return Vec::new();
        };

        let mut deps = Vec::new();
        for dep in &script.dependencies {
            match &dep.kind {
                FormScriptDependencyKind::ColumnAccess { column }
                | FormScriptDependencyKind::IndexedAccess { column, .. }
                    if dep.target_table == self.current_table =>
                {
                    if let Some(index) = self.field_index_by_key.get(column) {
                        deps.push(*index);
                    }
                }
                FormScriptDependencyKind::ColumnAccess { .. } => {
                    let fk_key = format!("{}_id", dep.target_table);
                    if let Some(index) = self.field_index_by_key.get(&fk_key) {
                        deps.push(*index);
                    }
                }
                FormScriptDependencyKind::IndexedAccess { .. }
                | FormScriptDependencyKind::SqlQuery { .. } => {}
            }
        }

        deps.sort_unstable();
        deps.dedup();
        deps
    }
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

    fn cached_row_key(table: &str, id: i64) -> String {
        format!("{table}:{id}")
    }

    fn steel_get_column(&self, table: &str, column: &str) -> Result<SteelVal, SteelVal> {
        let column_type = self
            .validate_column_type(table, column)
            .ok_or_else(|| SteelVal::StringV("Column access not available".into()))?;

        if table == self.current_table {
            let value = self
                .row_data
                .get(column)
                .cloned()
                .unwrap_or_default();
            return Ok(SteelVal::StringV(
                self.convert_value_to_steel_format(&value, Some(column_type)).into(),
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
            let value = self
                .row_data
                .get(column)
                .cloned()
                .unwrap_or_default();
            let parts = value.split(',').map(str::trim).collect::<Vec<_>>();
            let selected = parts
                .get(index as usize)
                .copied()
                .unwrap_or_default();
            return Ok(SteelVal::StringV(
                self.convert_value_to_steel_format(selected, Some(column_type)).into(),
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
        let cache_key = Self::cached_row_key(table, id);
        let value = self
            .related_row_cache
            .get(&cache_key)
            .and_then(|row| row.get(column))
            .cloned()
            .unwrap_or_default();

        Ok(SteelVal::StringV(
            self.convert_value_to_steel_format(&value, column_type).into(),
        ))
    }
}

pub async fn refresh_script_context(
    grpc_client: &mut GrpcClient,
    form_state: &mut FormState,
) -> Result<()> {
    if form_state.table_scripts.is_empty() {
        form_state.related_row_cache.clear();
        return Ok(());
    }

    let mut required_rows = HashSet::new();
    let related_tables = form_state
        .table_scripts
        .iter()
        .flat_map(|script| script.dependencies.iter())
        .filter(|dep| dep.target_table != form_state.table_name)
        .map(|dep| dep.target_table.clone())
        .collect::<HashSet<_>>();

    for table in related_tables {
        form_state.ensure_table_type_cache(grpc_client, &table).await?;
    }

    for script in form_state.table_scripts.iter().filter(|script| script.client_evaluable) {
        for dep in &script.dependencies {
            match &dep.kind {
                FormScriptDependencyKind::ColumnAccess { .. } if dep.target_table != form_state.table_name => {
                    let fk_key = format!("{}_id", dep.target_table);
                    let Some(id) = form_state
                        .field_value_by_key(&fk_key)
                        .and_then(|value| value.parse::<i64>().ok())
                    else {
                        continue;
                    };

                    let cache_key = ClientSteelContext::cached_row_key(&dep.target_table, id);
                    required_rows.insert(cache_key.clone());
                    if !form_state.related_row_cache.contains_key(&cache_key) {
                        if let Ok(response) = grpc_client
                            .get_table_data(
                                form_state.profile_name.clone(),
                                dep.target_table.clone(),
                                id,
                            )
                            .await
                        {
                            form_state.related_row_cache.insert(cache_key, response.data);
                        }
                    }
                }
                FormScriptDependencyKind::IndexedAccess { index, .. }
                    if dep.target_table != form_state.table_name =>
                {
                    let cache_key =
                        ClientSteelContext::cached_row_key(&dep.target_table, *index);
                    required_rows.insert(cache_key.clone());
                    if !form_state.related_row_cache.contains_key(&cache_key) {
                        if let Ok(response) = grpc_client
                            .get_table_data(
                                form_state.profile_name.clone(),
                                dep.target_table.clone(),
                                *index,
                            )
                            .await
                        {
                            form_state.related_row_cache.insert(cache_key, response.data);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    form_state
        .related_row_cache
        .retain(|key, _| required_rows.contains(key));

    Ok(())
}

pub fn recompute_script_fields(form_state: &mut FormState, mark_unsaved: bool) {
    let scripts = form_state
        .table_scripts
        .iter()
        .filter(|script| script.client_evaluable)
        .cloned()
        .collect::<Vec<_>>();

    if scripts.is_empty() {
        return;
    }

    let max_passes = scripts.len().max(1) * 3;
    for _ in 0..max_passes {
        let mut changed_in_pass = false;

        for script in &scripts {
            let Some(target_index) = form_state
                .fields
                .iter()
                .position(|field| field.data_key == script.target_column)
            else {
                continue;
            };

            let row_data = form_state
                .fields
                .iter()
                .zip(form_state.values.iter())
                .map(|(field, value)| (field.data_key.clone(), value.clone()))
                .collect::<HashMap<_, _>>();

            let computed_value = execute_client_script(
                &script.script,
                &form_state.table_name,
                row_data,
                form_state.related_row_cache.clone(),
                form_state.table_column_types.clone(),
            )
            .unwrap_or_default();

            if form_state.values.get(target_index) != Some(&computed_value) {
                form_state.set_field_value_with_mode(target_index, computed_value, mark_unsaved);
                changed_in_pass = true;
            }
        }

        if !changed_in_pass {
            break;
        }
    }
}

pub fn compute_script_field_updates(mut form_state: FormState) -> Vec<(usize, String)> {
    if form_state.table_scripts.is_empty() {
        return Vec::new();
    }

    recompute_script_fields(&mut form_state, false);

    form_state
        .fields
        .iter()
        .enumerate()
        .filter(|(_, field)| field.is_computed)
        .filter_map(|(index, _)| form_state.values.get(index).cloned().map(|value| (index, value)))
        .collect()
}

pub async fn compute_full_script_update(
    path: String,
    version: u64,
    mut grpc_client: GrpcClient,
    mut form_state: FormState,
) -> AsyncComputedFieldUpdate {
    let _ = refresh_script_context(&mut grpc_client, &mut form_state).await;
    let values = compute_script_field_updates(form_state.clone());

    AsyncComputedFieldUpdate {
        path,
        version,
        values,
        related_row_cache: Some(form_state.related_row_cache),
        table_column_types: Some(form_state.table_column_types),
        register_computed_fields: true,
    }
}

pub fn apply_computed_field_registration(
    editor: &mut canvas::FormEditor<FormState>,
) {
    let provider = FormComputedProvider::from_form_state(editor.data_provider());
    editor.register_computed_provider(&provider);
}

fn execute_client_script(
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
            ctx.steel_get_column(&table, &column).map_err(|e| e.to_string())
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
    let Ok(column_pattern) =
        Regex::new(r#"\(\s*steel_get_column\s+"([^"]+)"\s+"([^"]+)"\s*\)"#)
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
        form.set_table_scripts(vec![FormTableScript {
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "NUMERIC(10,2)".to_string(),
            script: r#"(+ (steel_get_column "invoice" "left") (steel_get_column "invoice" "right"))"#
                .to_string(),
            description: String::new(),
            dependencies: vec![
                FormScriptDependency {
                    target_table: "invoice".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "left".to_string(),
                    },
                },
                FormScriptDependency {
                    target_table: "invoice".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "right".to_string(),
                    },
                },
            ],
            client_evaluable: true,
        }]);

        recompute_script_fields(&mut form, true);

        assert_eq!(form.values[2], "3");
        assert!(form.fields[2].is_computed);
    }

    #[test]
    fn recomputes_cross_table_script_from_cached_row() {
        let mut form = FormState::new(
            "finance".to_string(),
            "invoice".to_string(),
            vec![
                make_field("department_id", "BIGINT", true),
                make_field("amount", "NUMERIC(10,2)", false),
                make_field("total", "NUMERIC(10,2)", false),
            ],
        );
        form.values = vec!["7".to_string(), "5".to_string(), String::new()];
        form.table_column_types.insert(
            "department".to_string(),
            HashMap::from([("bonus".to_string(), "NUMERIC(10,2)".to_string())]),
        );
        form.related_row_cache.insert(
            "department:7".to_string(),
            HashMap::from([("bonus".to_string(), "2".to_string())]),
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
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "amount".to_string(),
                    },
                },
                FormScriptDependency {
                    target_table: "department".to_string(),
                    kind: FormScriptDependencyKind::ColumnAccess {
                        column: "bonus".to_string(),
                    },
                },
            ],
            client_evaluable: true,
        }]);

        recompute_script_fields(&mut form, true);

        assert_eq!(form.values[2], "7");
    }
}
