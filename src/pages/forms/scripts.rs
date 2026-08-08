use crate::pages::forms::FormState;
use crate::pages::forms::runtime::{
    AsyncComputedFieldUpdate, ComputedFieldApplication, ComputedFieldUpdateKind,
};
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
    /// The field of the current row holding the referenced row's id: the link
    /// this dependency travels, resolved when the script was saved. Empty when
    /// no link is travelled -- a self-reference, or an aggregate.
    pub link_column: String,
    /// The first argument exactly as the script wrote it. The Steel runtime
    /// asks for its inputs by this text, so it keys the context.
    pub name_in_script: String,
    pub kind: FormScriptDependencyKind,
}

#[derive(Debug, Clone)]
pub enum FormScriptDependencyKind {
    ColumnAccess {
        column: String,
    },
    RelatedAggregate {
        operation: String,
        column: Option<String>,
        via_table: String,
    },
    QuantityEffect {
        operation: String,
        column: String,
    },
    Unsupported {
        dependency_type: String,
    },
}

#[derive(Debug, Clone)]
struct HydratedScriptValue {
    value: String,
    field_type: Option<String>,
    currency: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ScriptDependencyCache {
    column_values: HashMap<(String, i64, String), HydratedScriptValue>,
    aggregate_values: HashMap<(String, String, String, String), HydratedScriptValue>,
}

#[derive(Debug, Clone, Default)]
pub struct FormComputedProvider {
    current_table: String,
    field_index_by_key: HashMap<String, usize>,
    scripts_by_target_index: HashMap<usize, FormTableScript>,
    script_dependency_cache: ScriptDependencyCache,
    table_column_types: HashMap<String, HashMap<String, String>>,
    table_column_currencies: HashMap<String, HashMap<String, String>>,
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
        let client_evaluable = dependencies.iter().all(|dep| {
            matches!(
                dep.kind,
                FormScriptDependencyKind::ColumnAccess { .. }
                    | FormScriptDependencyKind::RelatedAggregate { .. }
                    | FormScriptDependencyKind::QuantityEffect { .. }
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
            "column_access" => FormScriptDependencyKind::ColumnAccess {
                column: value.column,
            },
            "quantity_effect" => FormScriptDependencyKind::QuantityEffect {
                operation: value.operation,
                column: value.column,
            },
            _ => FormScriptDependencyKind::Unsupported {
                dependency_type: value.dependency_type,
            },
        };

        Self {
            target_table: value.target_table,
            link_column: value.link_column,
            name_in_script: value.name_in_script,
            kind,
        }
    }
}

fn prepare_client_script_context(
    script: &FormTableScript,
    current_table: &str,
    row_data: &HashMap<String, String>,
    dependency_cache: &ScriptDependencyCache,
    table_column_types: &HashMap<String, HashMap<String, String>>,
    table_column_currencies: &HashMap<String, HashMap<String, String>>,
) -> std::result::Result<crate::steel::ClientSteelContext, String> {
    let mut column_values = HashMap::new();
    let mut aggregate_values = HashMap::new();

    for dependency in &script.dependencies {
        match &dependency.kind {
            FormScriptDependencyKind::ColumnAccess { column } => {
                let (value, field_type, currency) = if dependency.target_table == current_table
                {
                    let field_type = table_column_types
                        .get(&dependency.target_table)
                        .and_then(|columns| columns.get(column))
                        .ok_or_else(|| {
                            format!(
                                "Declared script input '{}.{}' has no type metadata",
                                dependency.target_table, column
                            )
                        })?;
                    (
                        row_data.get(column).cloned().ok_or_else(|| {
                            format!(
                                "Declared script input '{}.{}' is missing from the row snapshot",
                                dependency.target_table, column
                            )
                        })?,
                        field_type.as_str(),
                        table_column_currencies
                            .get(&dependency.target_table)
                            .and_then(|columns| columns.get(column))
                            .map(String::as_str),
                    )
                } else {
                    let foreign_key = dependency.link_column.clone();
                    let row_id = row_data
                        .get(&foreign_key)
                        .ok_or_else(|| {
                            format!(
                                "Declared script input '{}.{}' requires missing foreign key '{}'",
                                dependency.target_table, column, foreign_key
                            )
                        })?
                        .parse::<i64>()
                        .map_err(|_| {
                            format!("Foreign key '{}' is not a valid row id", foreign_key)
                        })?;
                    let hydrated = dependency_cache
                        .column_values
                        .get(&(dependency.target_table.clone(), row_id, column.clone()))
                        .ok_or_else(|| {
                            format!(
                                "Related value is not hydrated: {}.{} for row {}",
                                dependency.target_table, column, row_id
                            )
                        })?;
                    (
                        hydrated.value.clone(),
                        hydrated.field_type.as_deref().ok_or_else(|| {
                            format!(
                                "Hydrated script input '{}.{}' has no type metadata",
                                dependency.target_table, column
                            )
                        })?,
                        hydrated.currency.as_deref(),
                    )
                };
                if crate::steel::is_prohibited_type(field_type) {
                    return Err(format!(
                        "Script input '{}.{}' has a prohibited type",
                        dependency.target_table, column
                    ));
                }

                let value = crate::steel::script_value(&value, Some(field_type), currency)?;
                column_values.insert((dependency.name_in_script.clone(), column.clone()), value);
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
                let hydrated = dependency_cache
                    .aggregate_values
                    .get(&(
                        operation.clone(),
                        dependency.target_table.clone(),
                        column_name.to_string(),
                        via_table.clone(),
                    ))
                    .ok_or_else(|| {
                        format!(
                            "Aggregate value is not hydrated: {}({}.{} via {})",
                            operation, dependency.target_table, column_name, via_table
                        )
                    })?;

                let field_type = hydrated.field_type.as_deref();

                let value = if !hydrated.value.is_empty()
                    && matches!(operation.as_str(), "sum" | "min" | "max")
                    && field_type.is_some_and(|field_type| {
                        crate::steel::normalize_data_type(field_type) == "MONEY"
                    }) {
                    crate::steel::script_value(
                        &hydrated.value,
                        field_type,
                        hydrated.currency.as_deref(),
                    )?
                } else {
                    crate::steel::ScriptValue::Plain(hydrated.value.clone())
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
            FormScriptDependencyKind::QuantityEffect { .. } => {}
            FormScriptDependencyKind::Unsupported { dependency_type } => {
                return Err(format!(
                    "Unsupported client script dependency type '{}'",
                    dependency_type
                ));
            }
        }
    }

    let target_money_currency =
        if crate::steel::normalize_data_type(&script.target_column_type) == "MONEY" {
            Some(
                table_column_currencies
                    .get(current_table)
                    .and_then(|columns| columns.get(&script.target_column))
                    .cloned()
                    .ok_or_else(|| "Money target column has no currency".to_string())?,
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
            .filter(|(idx, _)| !form_state.is_reference_display(*idx))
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
            script_dependency_cache: form_state.script_dependency_cache.clone(),
            table_column_types: form_state.table_column_types.clone(),
            table_column_currencies: form_state.table_column_currencies.clone(),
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
            &self.script_dependency_cache,
            &self.table_column_types,
            &self.table_column_currencies,
        );
        match context.and_then(|context| {
            crate::steel::execute_client_script_typed(&script.script, &self.current_table, context)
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
                FormScriptDependencyKind::ColumnAccess { .. }
                | FormScriptDependencyKind::QuantityEffect { .. } => {
                    // The field that decides which row is read is the link's
                    // own column, which a table may declare more than once for
                    // the same target.
                    if let Some(index) = self.field_index_by_key.get(&dep.link_column) {
                        deps.push(*index);
                    }
                }
                FormScriptDependencyKind::Unsupported { .. }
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
    let needs_hydration = form_state
        .table_scripts
        .iter()
        .filter(|script| script.client_evaluable)
        .flat_map(|script| script.dependencies.iter())
        .any(|dependency| {
            matches!(
                dependency.kind,
                FormScriptDependencyKind::RelatedAggregate { .. }
            ) || matches!(
                dependency.kind,
                FormScriptDependencyKind::ColumnAccess { .. }
            ) && dependency.target_table != form_state.table_name
        });
    if !needs_hydration {
        form_state.script_dependency_cache = ScriptDependencyCache::default();
        return Ok(());
    }

    let row_data = form_state
        .canonical_row_data()
        .map_err(anyhow::Error::msg)?;
    let response = grpc_client
        .hydrate_script_dependencies(
            form_state.profile_name.clone(),
            form_state.table_name.clone(),
            form_state.id,
            row_data,
        )
        .await?;
    let mut cache = ScriptDependencyCache::default();
    for column in response.columns {
        cache.column_values.insert(
            (column.target_table, column.row_id, column.column),
            HydratedScriptValue {
                value: column.value,
                field_type: (!column.field_type.is_empty()).then_some(column.field_type),
                currency: (!column.currency.is_empty()).then_some(column.currency),
            },
        );
    }
    for aggregate in response.aggregates {
        cache.aggregate_values.insert(
            (
                aggregate.operation,
                aggregate.target_table,
                aggregate.column,
                aggregate.via_table,
            ),
            HydratedScriptValue {
                value: aggregate.value,
                field_type: (!aggregate.field_type.is_empty()).then_some(aggregate.field_type),
                currency: (!aggregate.currency.is_empty())
                    .then_some(aggregate.currency),
            },
        );
    }
    form_state.script_dependency_cache = cache;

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

            let row_data = form_state.canonical_row_data()?;

            let context = prepare_client_script_context(
                script,
                &form_state.table_name,
                &row_data,
                &form_state.script_dependency_cache,
                &form_state.table_column_types,
                &form_state.table_column_currencies,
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
        .filter(|(idx, _)| !form_state.is_reference_display(*idx))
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
        FormScriptDependencyKind::ColumnAccess { column } if dep.target_table == current_table => {
            column == changed_field_key
        }
        FormScriptDependencyKind::ColumnAccess { .. } if dep.target_table != current_table => {
            dep.link_column == changed_field_key
        }
        FormScriptDependencyKind::QuantityEffect { .. } => {
            dep.link_column == changed_field_key
        }
        FormScriptDependencyKind::Unsupported { .. }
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

    if let Err(error) = recompute_script_fields(&mut form_state, false) {
        return (Vec::new(), Some(error));
    }

    let values = form_state
        .fields
        .iter()
        .enumerate()
        .filter(|(index, field)| {
            field.is_computed && !form_state.is_reference_display(*index)
        })
        .filter_map(|(index, _)| {
            form_state
                .values
                .get(index)
                .cloned()
                .map(|value| (index, value))
        })
        .collect();
    (values, None)
}

pub async fn compute_full_script_update(
    path: String,
    version: u64,
    mut grpc_client: GrpcClient,
    mut form_state: FormState,
) -> AsyncComputedFieldUpdate {
    let outcome = match refresh_script_context(&mut grpc_client, &mut form_state).await {
        Ok(()) => {
            let (values, error) = compute_script_field_updates(form_state.clone());
            match error {
                Some(error) => Err(error),
                None => Ok(ComputedFieldApplication {
                    row_revision: None,
                    values,
                    script_dependency_cache: Some(form_state.script_dependency_cache),
                    register_computed_fields: true,
                }),
            }
        }
        Err(error) => Err(error.to_string()),
    };

    AsyncComputedFieldUpdate {
        editor_instance: crate::editor_instance::EditorInstanceId::canonical(path.clone()),
        path,
        version,
        kind: ComputedFieldUpdateKind::Hydrated,
        outcome,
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

    fn aggregate_dependency_cache(
        operation: &str,
        value: &str,
        field_type: Option<&str>,
        currency: Option<&str>,
    ) -> ScriptDependencyCache {
        ScriptDependencyCache {
            aggregate_values: HashMap::from([(
                (
                    operation.to_string(),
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
                    operation: "count".to_string(),
                    column: Some("price".to_string()),
                    via_table: "invoice".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let dependency_cache = aggregate_dependency_cache("count", "3", Some("money"), Some("EUR"));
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
                    operation: "min".to_string(),
                    column: Some("price".to_string()),
                    via_table: "invoice".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let dependency_cache = aggregate_dependency_cache("min", "", Some("money"), Some("EUR"));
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
                    operation: "sum".to_string(),
                    column: Some("price".to_string()),
                    via_table: "invoice".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let dependency_cache =
            aggregate_dependency_cache("sum", "12.5", Some("money"), Some("EUR"));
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
    fn prohibited_same_table_dependency_is_rejected_before_execution() {
        let script = FormTableScript {
            id: 1,
            target_column: "copy".to_string(),
            target_column_type: "TEXT".to_string(),
            script: "@created_at".to_string(),
            description: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "invoice".to_string(),
                link_column: "invoice".to_string(),
                name_in_script: "invoice".to_string(),
                kind: FormScriptDependencyKind::ColumnAccess {
                    column: "created_at".to_string(),
                },
            }],
            client_evaluable: true,
        };
        let row_data =
            HashMap::from([("created_at".to_string(), "2026-07-17T00:00:00Z".to_string())]);
        let table_column_types = HashMap::from([(
            "invoice".to_string(),
            HashMap::from([("created_at".to_string(), "TIMESTAMPTZ".to_string())]),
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
    fn unknown_dependency_type_disables_client_evaluation() {
        let script = FormTableScript::from(StoredTableScript {
            id: 1,
            target_column: "total".to_string(),
            target_column_type: "TEXT".to_string(),
            script: "\"value\"".to_string(),
            description: String::new(),
            dependencies: vec![PbScriptDependency {
                target_table: "invoice".to_string(),
                link_column: "invoice".to_string(),
                name_in_script: "invoice".to_string(),
                dependency_type: "future_dependency".to_string(),
                column: String::new(),
                operation: String::new(),
                via_table: String::new(),
            }],
            });

        assert!(!script.client_evaluable);
        assert!(matches!(
            script.dependencies[0].kind,
            FormScriptDependencyKind::Unsupported { .. }
        ));
    }

    #[test]
    fn quantity_effect_dependency_remains_client_evaluable() {
        let script = FormTableScript::from(StoredTableScript {
            id: 1,
            target_column: "processed".to_string(),
            target_column_type: "INT".to_string(),
            script: r#"(quantity-add "product" "stock" "5")"#.to_string(),
            description: String::new(),
            dependencies: vec![PbScriptDependency {
                target_table: "product".to_string(),
                link_column: "product".to_string(),
                name_in_script: "product".to_string(),
                dependency_type: "quantity_effect".to_string(),
                column: "stock".to_string(),
                operation: "add".to_string(),
                via_table: String::new(),
            }],
        });

        assert!(script.client_evaluable);
        assert!(matches!(
            script.dependencies[0].kind,
            FormScriptDependencyKind::QuantityEffect { .. }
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
}
