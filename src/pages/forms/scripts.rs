use crate::pages::forms::FormState;
use crate::pages::forms::runtime::AsyncComputedFieldUpdate;
use crate::services::grpc_client::GrpcClient;
use anyhow::Result;
use common::proto::komp_ac::table_script::{
    GetTableScriptsResponse, ScriptDependency as PbScriptDependency, StoredTableScript,
};
use std::collections::{HashMap, HashSet, VecDeque};
use tui_pages::canvas::{ComputedContext, ComputedProvider};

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
    RelatedAggregate {
        operation: String,
        column: Option<String>,
        via_table: String,
    },
    SqlQuery { query_fragment: String },
    Unsupported { dependency_type: String },
}

#[derive(Debug, Clone, Default)]
pub struct FormComputedProvider {
    current_table: String,
    field_index_by_key: HashMap<String, usize>,
    scripts_by_target_index: HashMap<usize, FormTableScript>,
    related_row_cache: HashMap<String, HashMap<String, String>>,
    table_column_types: HashMap<String, HashMap<String, String>>,
    table_base_currencies: HashMap<String, String>,
}

pub fn form_scripts_from_response(value: GetTableScriptsResponse) -> Vec<FormTableScript> {
    value
        .scripts
        .into_iter()
        .map(FormTableScript::from)
        .collect()
}

impl From<StoredTableScript> for FormTableScript {
    fn from(value: StoredTableScript) -> Self {
        let dependencies: Vec<FormScriptDependency> = value
            .dependencies
            .into_iter()
            .map(FormScriptDependency::from)
            .collect();
        let client_evaluable = dependencies
            .iter()
            .all(|dep| {
                matches!(
                    dep.kind,
                    FormScriptDependencyKind::ColumnAccess { .. }
                        | FormScriptDependencyKind::RelatedAggregate { .. }
                )
            });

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
            "related_aggregate" => FormScriptDependencyKind::RelatedAggregate {
                operation: value.operation,
                column: (!value.column.is_empty()).then_some(value.column),
                via_table: value.via_table,
            },
            "sql_query" => FormScriptDependencyKind::SqlQuery {
                query_fragment: value.query_fragment,
            },
            "column_access" => FormScriptDependencyKind::ColumnAccess {
                column: value.column,
            },
            _ => FormScriptDependencyKind::Unsupported {
                dependency_type: value.dependency_type,
            },
        };

        Self {
            target_table: value.target_table,
            kind,
        }
    }
}

fn prepare_client_script_context(
    script: &FormTableScript,
    current_table: &str,
    row_data: &HashMap<String, String>,
    related_row_cache: &HashMap<String, HashMap<String, String>>,
    table_column_types: &HashMap<String, HashMap<String, String>>,
    table_base_currencies: &HashMap<String, String>,
) -> std::result::Result<crate::steel::ClientSteelContext, String> {
    let mut column_values = HashMap::new();
    let mut aggregate_values = HashMap::new();

    for dependency in &script.dependencies {
        match &dependency.kind {
            FormScriptDependencyKind::ColumnAccess { column } => {
                let field_type = table_column_types
                    .get(&dependency.target_table)
                    .and_then(|columns| columns.get(column))
                    .ok_or_else(|| {
                        format!(
                            "Declared script input '{}.{}' has no type metadata",
                            dependency.target_table, column
                        )
                    })?;
                if crate::steel::is_prohibited_type(field_type) {
                    return Err(format!(
                        "Script input '{}.{}' has a prohibited type",
                        dependency.target_table, column
                    ));
                }

                let value = if dependency.target_table == current_table {
                    row_data.get(column).cloned().ok_or_else(|| {
                        format!(
                            "Declared script input '{}.{}' is missing from the row snapshot",
                            dependency.target_table, column
                        )
                    })?
                } else {
                    let foreign_key = format!("{}_id", dependency.target_table);
                    let row_id = row_data
                        .get(&foreign_key)
                        .ok_or_else(|| {
                            format!(
                                "Declared script input '{}.{}' requires missing foreign key '{}'",
                                dependency.target_table, column, foreign_key
                            )
                        })?
                        .parse::<i64>()
                        .map_err(|_| format!("Foreign key '{}' is not a valid row id", foreign_key))?;
                    related_row_cache
                        .get(&crate::steel::related_row_cache_key(
                            &dependency.target_table,
                            row_id,
                        ))
                        .and_then(|row| row.get(column))
                        .cloned()
                        .ok_or_else(|| {
                            format!(
                                "Related value is not hydrated: {}.{} for row {}",
                                dependency.target_table, column, row_id
                            )
                        })?
                };

                let value = crate::steel::script_value(
                    &value,
                    Some(field_type),
                    table_base_currencies
                        .get(&dependency.target_table)
                        .map(String::as_str),
                )?;
                column_values.insert(
                    (dependency.target_table.clone(), column.clone()),
                    value,
                );
            }
            FormScriptDependencyKind::RelatedAggregate {
                operation,
                column,
                via_table,
            } => {
                let valid_arguments = match operation.as_str() {
                    "count_rows" | "exists" => column.is_none(),
                    "sum" | "min" | "max" | "count" | "count_distinct" | "any" | "all" => {
                        column.is_some()
                    }
                    _ => false,
                };
                if !valid_arguments {
                    return Err(format!(
                        "Aggregate '{}' has invalid column arguments",
                        operation
                    ));
                }

                let column_name = column.as_deref().unwrap_or("");
                let cache_key = crate::steel::aggregate_cache_key(
                    operation,
                    &dependency.target_table,
                    column_name,
                    via_table,
                );
                let value = related_row_cache
                    .get(&cache_key)
                    .and_then(|entry| entry.get("value"))
                    .cloned()
                    .ok_or_else(|| {
                        format!(
                            "Aggregate value is not hydrated: {}({}.{} via {})",
                            operation, dependency.target_table, column_name, via_table
                        )
                    })?;

                let field_type = column
                    .as_ref()
                    .map(|column| {
                        table_column_types
                            .get(&dependency.target_table)
                            .and_then(|columns| columns.get(column))
                            .map(String::as_str)
                            .ok_or_else(|| {
                                format!(
                                    "Declared aggregate input '{}.{}' has no type metadata",
                                    dependency.target_table, column
                                )
                            })
                    })
                    .transpose()?;

                let value = if !value.is_empty()
                    && matches!(operation.as_str(), "sum" | "min" | "max")
                    && field_type.is_some_and(|field_type| {
                        crate::steel::normalize_data_type(field_type) == "MONEY"
                    })
                {
                    crate::steel::script_value(
                        &value,
                        field_type,
                        table_base_currencies
                            .get(&dependency.target_table)
                            .map(String::as_str),
                    )?
                } else {
                    crate::steel::ScriptValue::Plain(value)
                };
                aggregate_values.insert(
                    (
                        operation.clone(),
                        dependency.target_table.clone(),
                        column.clone().unwrap_or_default(),
                        via_table.clone(),
                    ),
                    value,
                );
            }
            FormScriptDependencyKind::SqlQuery { .. } => {
                return Err("SQL dependencies cannot be evaluated by the client".to_string());
            }
            FormScriptDependencyKind::Unsupported { dependency_type } => {
                return Err(format!(
                    "Unsupported client script dependency type '{}'",
                    dependency_type
                ));
            }
        }
    }

    let target_money_currency = if crate::steel::normalize_data_type(&script.target_column_type)
        == "MONEY"
    {
        Some(
            table_base_currencies
                .get(current_table)
                .cloned()
                .ok_or_else(|| "Money target table has no base currency".to_string())?,
        )
    } else {
        None
    };

    Ok(crate::steel::ClientSteelContext::new(
        column_values,
        aggregate_values,
        row_data.keys().cloned().collect(),
        target_money_currency,
    ))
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
            table_base_currencies: form_state.table_base_currencies.clone(),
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

        let context = prepare_client_script_context(
            script,
            &self.current_table,
            &row_data,
            &self.related_row_cache,
            &self.table_column_types,
            &self.table_base_currencies,
        );
        match context.and_then(|context| {
            crate::steel::execute_client_script_typed(
                &script.script,
                &self.current_table,
                context,
            )
        }) {
            Ok(value) => value.unwrap_or_default(),
            Err(error) => {
                tracing::error!(
                    "Computed script for '{}' failed: {}",
                    script.target_column,
                    error
                );
                String::new()
            }
        }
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
                FormScriptDependencyKind::SqlQuery { .. }
                | FormScriptDependencyKind::Unsupported { .. }
                | FormScriptDependencyKind::RelatedAggregate { .. } => {}
            }
        }

        deps.sort_unstable();
        deps.dedup();
        deps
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
    let aggregate_cache_keys = form_state
        .table_scripts
        .iter()
        .flat_map(|script| script.dependencies.iter())
        .filter_map(|dependency| match &dependency.kind {
            FormScriptDependencyKind::RelatedAggregate {
                operation,
                column,
                via_table,
            } => Some(crate::steel::aggregate_cache_key(
                operation,
                &dependency.target_table,
                column.as_deref().unwrap_or(""),
                via_table,
            )),
            _ => None,
        })
        .collect::<HashSet<_>>();
    required_rows.extend(aggregate_cache_keys.iter().cloned());
    for cache_key in &aggregate_cache_keys {
        form_state.related_row_cache.remove(cache_key);
    }
    if !aggregate_cache_keys.is_empty() {
        let row_data = form_state
            .fields
            .iter()
            .zip(form_state.values.iter())
            .map(|(field, value)| (field.data_key.clone(), value.clone()))
            .collect::<HashMap<_, _>>();
        let response = grpc_client
            .get_script_dependency_values(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                form_state.id,
                row_data,
            )
            .await?;
        for value in response.values {
            let cache_key = crate::steel::aggregate_cache_key(
                &value.operation,
                &value.target_table,
                &value.column,
                &value.via_table,
            );
            required_rows.insert(cache_key.clone());
            form_state.related_row_cache.insert(
                cache_key,
                HashMap::from([("value".to_string(), value.value)]),
            );
        }
    }
    let related_tables = form_state
        .table_scripts
        .iter()
        .flat_map(|script| script.dependencies.iter())
        .filter(|dep| dep.target_table != form_state.table_name)
        .map(|dep| dep.target_table.clone())
        .collect::<HashSet<_>>();

    for table in related_tables {
        form_state
            .ensure_table_type_cache(grpc_client, &table)
            .await?;
    }

    for script in form_state
        .table_scripts
        .iter()
        .filter(|script| script.client_evaluable)
    {
        for dep in &script.dependencies {
            match &dep.kind {
                FormScriptDependencyKind::ColumnAccess { .. }
                    if dep.target_table != form_state.table_name =>
                {
                    let fk_key = format!("{}_id", dep.target_table);
                    let Some(id) = form_state
                        .field_value_by_key(&fk_key)
                        .and_then(|value| value.parse::<i64>().ok())
                    else {
                        continue;
                    };

                    let cache_key = crate::steel::related_row_cache_key(&dep.target_table, id);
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
                            form_state
                                .related_row_cache
                                .insert(cache_key, response.data);
                        }
                    }
                }
                FormScriptDependencyKind::RelatedAggregate { .. } => {}
                _ => {}
            }
        }
    }

    form_state
        .related_row_cache
        .retain(|key, _| required_rows.contains(key));

    Ok(())
}

pub fn recompute_script_fields(
    form_state: &mut FormState,
    mark_unsaved: bool,
) -> std::result::Result<(), String> {
    let scripts = form_state
        .table_scripts
        .iter()
        .filter(|script| script.client_evaluable)
        .cloned()
        .collect::<Vec<_>>();

    if scripts.is_empty() {
        return Ok(());
    }

    let mut errors = HashSet::new();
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

            let context = prepare_client_script_context(
                script,
                &form_state.table_name,
                &row_data,
                &form_state.related_row_cache,
                &form_state.table_column_types,
                &form_state.table_base_currencies,
            );
            let computed_value = match context.and_then(|context| {
                crate::steel::execute_client_script_typed(
                    &script.script,
                    &form_state.table_name,
                    context,
                )
            }) {
                Ok(value) => value.unwrap_or_default(),
                Err(error) => {
                    errors.insert(format!("{}: {}", script.target_column, error));
                    String::new()
                }
            };

            if form_state.values.get(target_index) != Some(&computed_value) {
                form_state.set_field_value_with_mode(target_index, computed_value, mark_unsaved);
                changed_in_pass = true;
            }
        }

        if !changed_in_pass {
            break;
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        let mut errors = errors.into_iter().collect::<Vec<_>>();
        errors.sort();
        Err(errors.join("; "))
    }
}

fn client_script_target_index_map(form_state: &FormState) -> HashMap<String, usize> {
    let field_index_by_key = form_state
        .fields
        .iter()
        .enumerate()
        .map(|(idx, field)| (field.data_key.as_str(), idx))
        .collect::<HashMap<_, _>>();

    form_state
        .table_scripts
        .iter()
        .filter(|script| script.client_evaluable)
        .filter_map(|script| {
            field_index_by_key
                .get(script.target_column.as_str())
                .copied()
                .map(|idx| (script.target_column.clone(), idx))
        })
        .collect()
}

fn script_depends_on_field(
    script: &FormTableScript,
    current_table: &str,
    changed_field_key: &str,
) -> bool {
    script.dependencies.iter().any(|dep| match &dep.kind {
        FormScriptDependencyKind::ColumnAccess { column }
            if dep.target_table == current_table =>
        {
            column == changed_field_key
        }
        FormScriptDependencyKind::ColumnAccess { .. } if dep.target_table != current_table => {
            format!("{}_id", dep.target_table) == changed_field_key
        }
        FormScriptDependencyKind::SqlQuery { .. }
        | FormScriptDependencyKind::Unsupported { .. }
        | FormScriptDependencyKind::RelatedAggregate { .. }
        | FormScriptDependencyKind::ColumnAccess { .. } => false,
    })
}

pub fn clear_dependent_script_fields(form_state: &mut FormState, changed_field_index: usize) {
    if form_state.table_scripts.is_empty() {
        return;
    }

    let Some(changed_field) = form_state.fields.get(changed_field_index) else {
        return;
    };

    let target_index_by_key = client_script_target_index_map(form_state);
    if target_index_by_key.is_empty() {
        return;
    }

    let current_table = form_state.table_name.clone();
    let client_scripts = form_state
        .table_scripts
        .iter()
        .filter(|script| script.client_evaluable)
        .cloned()
        .collect::<Vec<_>>();
    let mut pending_keys = VecDeque::from([changed_field.data_key.clone()]);
    let mut visited_keys = HashSet::new();
    let mut cleared_targets = HashSet::new();

    while let Some(changed_key) = pending_keys.pop_front() {
        if !visited_keys.insert(changed_key.clone()) {
            continue;
        }

        for script in &client_scripts {
            if !script_depends_on_field(script, &current_table, &changed_key) {
                continue;
            }

            let Some(&target_index) = target_index_by_key.get(&script.target_column) else {
                continue;
            };

            if !cleared_targets.insert(target_index) {
                continue;
            }

            form_state.set_field_value_with_mode(target_index, String::new(), false);
            pending_keys.push_back(script.target_column.clone());
        }
    }
}

pub fn compute_script_field_updates(
    mut form_state: FormState,
) -> (Vec<(usize, String)>, Option<String>) {
    if form_state.table_scripts.is_empty() {
        return (Vec::new(), None);
    }

    let error = recompute_script_fields(&mut form_state, false).err();

    let values = form_state
        .fields
        .iter()
        .enumerate()
        .filter(|(_, field)| field.is_computed)
        .filter_map(|(index, _)| {
            form_state
                .values
                .get(index)
                .cloned()
                .map(|value| (index, value))
        })
        .collect();
    (values, error)
}

pub async fn compute_full_script_update(
    path: String,
    version: u64,
    mut grpc_client: GrpcClient,
    mut form_state: FormState,
) -> AsyncComputedFieldUpdate {
    let (values, error) = match refresh_script_context(&mut grpc_client, &mut form_state).await {
        Ok(()) => compute_script_field_updates(form_state.clone()),
        Err(error) => {
            let client_targets = form_state
                .table_scripts
                .iter()
                .filter(|script| script.client_evaluable)
                .map(|script| script.target_column.as_str())
                .collect::<HashSet<_>>();
            let values = form_state
                .fields
                .iter()
                .enumerate()
                .filter(|(_, field)| client_targets.contains(field.data_key.as_str()))
                .map(|(index, _)| (index, String::new()))
                .collect();
            (values, Some(error.to_string()))
        }
    };

    AsyncComputedFieldUpdate {
        editor_instance: crate::editor_instance::EditorInstanceId::canonical(path.clone()),
        path,
        version,
        row_revision: None,
        values,
        related_row_cache: Some(form_state.related_row_cache),
        table_column_types: Some(form_state.table_column_types),
        register_computed_fields: true,
        error,
    }
}

pub fn apply_computed_field_registration(editor: &mut tui_pages::canvas::FormEditor<FormState>) {
    let provider = FormComputedProvider::from_form_state(editor.data_provider());
    editor.register_computed_provider(&provider);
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
                make_field("department_id", "BIGINT", true),
                make_field("amount", "NUMERIC(10,2)", false),
                make_field("total", "NUMERIC(10,2)", false),
            ],
        );
        form.values = vec!["7".to_string(), "5".to_string(), String::new()];
        form.table_column_types.insert(
            "invoice".to_string(),
            HashMap::from([
                ("department_id".to_string(), "BIGINT".to_string()),
                ("amount".to_string(), "NUMERIC(10,2)".to_string()),
                ("total".to_string(), "NUMERIC(10,2)".to_string()),
            ]),
        );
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

        recompute_script_fields(&mut form, true).expect("script should recompute");

        assert_eq!(form.values[2], "7");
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
            &HashMap::new(),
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
                kind: FormScriptDependencyKind::RelatedAggregate {
                    operation: "count".to_string(),
                    column: Some("price".to_string()),
                    via_table: "invoice".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let cache_key = crate::steel::aggregate_cache_key(
            "count",
            "items",
            "price",
            "invoice",
        );
        let related_row_cache = HashMap::from([(
            cache_key,
            HashMap::from([("value".to_string(), "3".to_string())]),
        )]);
        let table_column_types = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), "money".to_string())]),
        )]);
        let table_base_currencies = HashMap::from([("items".to_string(), "EUR".to_string())]);

        let context = prepare_client_script_context(
            &script,
            "invoice",
            &HashMap::new(),
            &related_row_cache,
            &table_column_types,
            &table_base_currencies,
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
                kind: FormScriptDependencyKind::RelatedAggregate {
                    operation: "min".to_string(),
                    column: Some("price".to_string()),
                    via_table: "invoice".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let cache_key = crate::steel::aggregate_cache_key(
            "min",
            "items",
            "price",
            "invoice",
        );
        let related_row_cache = HashMap::from([(
            cache_key,
            HashMap::from([("value".to_string(), String::new())]),
        )]);
        let table_column_types = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), "money".to_string())]),
        )]);
        let table_base_currencies = HashMap::from([("items".to_string(), "EUR".to_string())]);

        let context = prepare_client_script_context(
            &script,
            "invoice",
            &HashMap::new(),
            &related_row_cache,
            &table_column_types,
            &table_base_currencies,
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
                kind: FormScriptDependencyKind::RelatedAggregate {
                    operation: "sum".to_string(),
                    column: Some("price".to_string()),
                    via_table: "invoice".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let cache_key = crate::steel::aggregate_cache_key(
            "sum",
            "items",
            "price",
            "invoice",
        );
        let related_row_cache = HashMap::from([(
            cache_key,
            HashMap::from([("value".to_string(), "12.5".to_string())]),
        )]);
        let table_column_types = HashMap::from([(
            "items".to_string(),
            HashMap::from([("price".to_string(), "money".to_string())]),
        )]);
        let table_base_currencies = HashMap::from([
            ("invoice".to_string(), "EUR".to_string()),
            ("items".to_string(), "EUR".to_string()),
        ]);

        let context = prepare_client_script_context(
            &script,
            "invoice",
            &HashMap::new(),
            &related_row_cache,
            &table_column_types,
            &table_base_currencies,
        )
        .expect("money sum should prepare as money");
        let result = crate::steel::execute_client_script_typed(&script.script, "invoice", context)
            .expect("matching money aggregate should satisfy money target");

        assert_eq!(result.as_deref(), Some("12.5"));
    }

    #[test]
    fn prohibited_same_table_dependency_is_rejected_before_execution() {
        let script = FormTableScript {
            id: 1,
            target_column: "copy".to_string(),
            target_column_type: "TEXT".to_string(),
            script: "@created_at".to_string(),
            description: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "invoice".to_string(),
                kind: FormScriptDependencyKind::ColumnAccess {
                    column: "created_at".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let row_data = HashMap::from([(
            "created_at".to_string(),
            "2026-07-17T00:00:00Z".to_string(),
        )]);
        let table_column_types = HashMap::from([(
            "invoice".to_string(),
            HashMap::from([("created_at".to_string(), "TIMESTAMPTZ".to_string())]),
        )]);

        let error = prepare_client_script_context(
            &script,
            "invoice",
            &row_data,
            &HashMap::new(),
            &table_column_types,
            &HashMap::new(),
        )
        .expect_err("prohibited type must not enter the Steel context");

        assert!(error.contains("prohibited type"));
    }

    #[test]
    fn unknown_dependency_type_disables_client_evaluation() {
        let script = FormTableScript::from(StoredTableScript {
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "TEXT".to_string(),
            script: "\"value\"".to_string(),
            description: String::new(),
            dependencies: vec![PbScriptDependency {
                target_table: "invoice".to_string(),
                dependency_type: "future_dependency".to_string(),
                column: String::new(),
                query_fragment: String::new(),
                operation: String::new(),
                via_table: String::new(),
            }],
            recompute_on_dependency_change: false,
        });

        assert!(!script.client_evaluable);
        assert!(matches!(
            script.dependencies[0].kind,
            FormScriptDependencyKind::Unsupported { .. }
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
                make_field("department_id", "BIGINT", true),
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
                kind: FormScriptDependencyKind::ColumnAccess {
                    column: "bonus".to_string(),
                },
            }],
            client_evaluable: true,
        }]);

        clear_dependent_script_fields(&mut form, 0);

        assert_eq!(form.values[1], "");
    }
}
