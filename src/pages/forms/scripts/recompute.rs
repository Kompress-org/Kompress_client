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
        let operation = AggregateOperation::try_from(aggregate.operation)?;
        if matches!(operation, AggregateOperation::CountRows | AggregateOperation::Exists) != aggregate.column.is_empty() {
            anyhow::bail!("Hydrated aggregate '{operation}' has invalid column arguments");
        }
        cache.aggregate_values.insert(
            (
                operation,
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
            let context = context.map(|context| {
                context.with_money_rounding(
                    form_state.column_money_rounding.get(&script.target_column).copied().unwrap_or_default(),
                )
            });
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
        FormScriptDependencyKind::LedgerEffect { .. } => {
            dep.link_column == changed_field_key
        }
        FormScriptDependencyKind::RelatedAggregate { .. }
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
