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
        operation: AggregateOperation,
        column: Option<String>,
        via_table: String,
    },
    LedgerEffect {
        operation: LedgerEffectOperation,
        column: String,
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
    aggregate_values: HashMap<(AggregateOperation, String, String, String), HydratedScriptValue>,
}

#[derive(Debug, Clone, Default)]
pub struct FormComputedProvider {
    current_table: String,
    field_index_by_key: HashMap<String, usize>,
    scripts_by_target_index: HashMap<usize, FormTableScript>,
    script_dependency_cache: ScriptDependencyCache,
    table_column_types: HashMap<String, HashMap<String, String>>,
    column_money_rounding: HashMap<String, MoneyRounding>,
    table_column_currencies: HashMap<String, HashMap<String, String>>,
}

pub fn form_scripts_from_response(value: GetTableScriptsResponse) -> Result<Vec<FormTableScript>> {
    value
        .scripts
        .into_iter()
        .map(FormTableScript::try_from)
        .collect()
}

impl TryFrom<StoredTableScript> for FormTableScript {
    type Error = anyhow::Error;

    fn try_from(value: StoredTableScript) -> Result<Self> {
        let dependencies: Vec<FormScriptDependency> = value
            .dependencies
            .into_iter()
            .map(FormScriptDependency::try_from)
            .collect::<Result<_>>()?;
        let client_evaluable = dependencies.iter().all(|dep| {
            matches!(
                dep.kind,
                FormScriptDependencyKind::ColumnAccess { .. }
                    | FormScriptDependencyKind::RelatedAggregate { .. }
                    | FormScriptDependencyKind::LedgerEffect { .. }
            )
        });

        Ok(Self {
            id: value.id,
            target_column: value.target_column,
            target_column_type: value.target_column_type,
            script: value.script,
            description: value.description,
            dependencies,
            client_evaluable,
        })
    }
}

impl TryFrom<PbScriptDependency> for FormScriptDependency {
    type Error = anyhow::Error;

    fn try_from(value: PbScriptDependency) -> Result<Self> {
        use common::proto::komp_ac::table_script::{ScriptDependencyKind, script_dependency::Operation};
        let kind = match (ScriptDependencyKind::try_from(value.dependency_type), value.operation) {
            (Ok(ScriptDependencyKind::RelatedAggregate), Some(Operation::AggregateOperation(operation))) => {
                let operation = AggregateOperation::try_from(operation)?;
                let column = (!value.column.is_empty()).then_some(value.column);
                if matches!(operation, AggregateOperation::CountRows | AggregateOperation::Exists) != column.is_none() {
                    anyhow::bail!("Aggregate '{operation}' has invalid column arguments");
                }
                FormScriptDependencyKind::RelatedAggregate {
                    operation,
                    column,
                    via_table: value.via_table,
                }
            }
            (Ok(ScriptDependencyKind::ColumnAccess), None) => FormScriptDependencyKind::ColumnAccess {
                column: value.column,
            },
            (Ok(ScriptDependencyKind::LedgerEffect), Some(Operation::LedgerOperation(operation))) => {
                FormScriptDependencyKind::LedgerEffect {
                    operation: LedgerEffectOperation::try_from(operation)?,
                    column: value.column,
                }
            }
            _ => anyhow::bail!("Invalid script dependency kind or operation"),
        };

        Ok(Self {
            target_table: value.target_table,
            link_column: value.link_column,
            name_in_script: value.name_in_script,
            kind,
        })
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
                let valid_arguments = match operation {
                    AggregateOperation::CountRows | AggregateOperation::Exists => column.is_none(),
                    AggregateOperation::Sum | AggregateOperation::Min | AggregateOperation::Max | AggregateOperation::Count | AggregateOperation::CountDistinct | AggregateOperation::Any | AggregateOperation::All => {
                        column.is_some()
                    }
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
                        *operation,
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
                    && matches!(operation, AggregateOperation::Sum | AggregateOperation::Min | AggregateOperation::Max)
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
                        *operation,
                        dependency.target_table.clone(),
                        column.clone().unwrap_or_default(),
                        via_table.clone(),
                    ),
                    value,
                );
            }
            FormScriptDependencyKind::LedgerEffect { .. } => {}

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
