fn has_calculated_link(form: &FormState) -> bool {
    form.table_scripts.iter().any(|script| {
        script.client_evaluable && script.target_column_type.link_target().is_some()
    })
}

pub async fn refresh_script_fields(
    grpc_client: &mut GrpcClient,
    form_state: &mut FormState,
    mark_unsaved: bool,
) -> Result<()> {
    let copies = refresh_linked_context(grpc_client, form_state).await?;
    recompute_script_fields(form_state, mark_unsaved).map_err(anyhow::Error::msg)?;
    // Setting a changed link clears old projections. Install the new ones last.
    if let Some(copies) = copies {
        form_state.apply_saved_linked_values(copies);
    }
    Ok(())
}

/// The links whose copies a script reads but the form neither shows nor holds,
/// because the link moved or its values were accepted again. What was loaded
/// stays until its link changes, so edits of other fields load nothing.
fn copies_to_load(form: &FormState) -> Vec<kompress_app::scripts::LinkedValueSource> {
    // The server aggregates with the whole row, so there every copy counts.
    let needed = |column: &str| form.table_scripts.iter()
        .filter(|script| script.client_evaluable)
        .any(|script| script_depends_on_field(script, &form.table_name, column)
            || script.dependencies.iter().any(|dependency|
                matches!(dependency.kind, FormScriptDependencyKind::RelatedAggregate { .. })));
    form.moved_links().into_iter()
        .filter(|(_, record)| record.is_some())
        .map(|(link, _)| form.copied_through(link))
        .filter(|sources| sources.iter().flat_map(|source| &source.columns)
            .any(|column| form.lacks_copy(&column.output) && needed(&column.output)))
        .flatten()
        .cloned()
        .collect()
}

/// Keeps the copies the form does not show and returns them. Shown ones arrive
/// with the background load of their link, which also tracks their overrides.
fn keep_hidden_copies(
    form: &mut FormState,
    mut copies: HashMap<String, String>,
) -> HashMap<String, String> {
    copies.retain(|column, _| !form.fields.iter().any(|field| field.data_key == *column));
    form.apply_saved_linked_values(copies.clone());
    copies
}

fn value_writes(form: &FormState) -> Result<kompress_app::scripts::ValueWrites> {
    Ok(kompress_app::scripts::ValueWrites {
        submitted: form.override_writes().map_err(anyhow::Error::msg)?,
        stored_manual: form.baseline_manual.clone(),
    })
}

/// Reads the missing copies the way a save takes them over.
async fn load_missing_copies(
    grpc_client: &GrpcClient,
    form: &mut FormState,
) -> Result<Option<HashMap<String, String>>> {
    let sources = copies_to_load(form);
    if sources.is_empty() {
        return Ok(None);
    }
    let row = form.script_row_data().map_err(anyhow::Error::msg)?;
    let copies = kompress_app::scripts::saved_linked_values(
        grpc_client, &form.profile_name, &sources, &form.stored_row_data,
        &row, &value_writes(form)?, &form.accepted_links(),
    ).await?;
    Ok(Some(keep_hidden_copies(form, copies)))
}

/// Resolve generated links on a snapshot first. The live form keeps all
/// edits and receives results only after every dependency has loaded.
async fn refresh_linked_context(
    grpc_client: &mut GrpcClient,
    form: &mut FormState,
) -> Result<Option<HashMap<String, String>>> {
    if !has_calculated_link(form) {
        let copies = load_missing_copies(grpc_client, form).await?;
        load_script_cache(grpc_client, form).await?;
        return Ok(copies);
    }
    let overrides = value_writes(form)?;
    let mut pending = kompress_app::scripts::ScriptWriteBatch {
        scripts: form.table_scripts.clone(),
        sources: form.linked_value_sources.clone(),
    };
    let mut candidate = form.clone();
    let mut copies = HashMap::new();
    loop {
        let batch = pending.take_ready(&form.table_name)?;
        if !batch.sources.is_empty() {
            let row = candidate.script_row_data().map_err(anyhow::Error::msg)?;
            copies.extend(kompress_app::scripts::saved_linked_values(
                grpc_client, &form.profile_name, &batch.sources, &form.stored_row_data,
                &row, &overrides, &candidate.accepted_links(),
            ).await?);
            candidate.apply_saved_linked_values(copies.clone());
        }
        if pending.scripts.is_empty() && pending.sources.is_empty() {
            break;
        }
        candidate.table_scripts = batch.scripts;
        load_script_cache(grpc_client, &mut candidate).await?;
        recompute_script_fields(&mut candidate, false).map_err(anyhow::Error::msg)?;
        // Hidden outputs must also feed later batches, without changing the saved baseline.
        candidate.stored_row_data.extend(candidate.hidden_script_values.drain());
    }
    candidate.table_scripts = form.table_scripts.clone();
    load_script_cache(grpc_client, &mut candidate).await?;
    form.script_dependency_cache = candidate.script_dependency_cache;
    form.apply_saved_linked_values(copies.clone());
    Ok(Some(copies))
}

async fn load_script_cache(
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
            ) && !dependency.link_column.is_empty()
        });
    if !needs_hydration {
        form_state.script_dependency_cache = ScriptDependencyCache::default();
        return Ok(());
    }

    let row_data = form_state
        .script_row_data()
        .map_err(anyhow::Error::msg)?;
    let schema = grpc_client.get_table_structure(form_state.profile_name.clone(), form_state.table_name.clone()).await?;
    let row_data = kompress_app::value::convert_hydration_data(&row_data, &schema).map_err(anyhow::Error::msg)?;
    let response = grpc_client
        .hydrate_script_dependencies(
            form_state.profile_name.clone(),
            form_state.table_name.clone(),
            form_state.id,
            row_data,
            form_state.accepted_links(),
        )
        .await?;
    form_state.script_dependency_cache = ScriptDependencyCache::from_response(response)?;

    Ok(())
}

/// Aggregates and generated links can change which external values an edit reads.
pub fn script_edits_need_hydration(form_state: &FormState) -> bool {
    has_calculated_link(form_state) || form_state
        .table_scripts
        .iter()
        .filter(|script| script.client_evaluable)
        .flat_map(|script| script.dependencies.iter())
        .any(|dependency| {
            matches!(dependency.kind, FormScriptDependencyKind::RelatedAggregate { .. })
        })
}

pub fn recompute_script_fields(
    form_state: &mut FormState,
    mark_unsaved: bool,
) -> std::result::Result<(), String> {
    let target_indices = client_script_target_index_map(form_state);
    // Targets the form does not show are still calculated, because other scripts may read them.
    let scripts = form_state
        .table_scripts
        .iter()
        .filter(|script| script.client_evaluable)
        .cloned()
        .collect::<Vec<_>>();

    if scripts.is_empty() {
        return Ok(());
    }

    let rounding = scripts.iter().map(|script| {
        (
            script.target_column.clone(),
            form_state.column_money_rounding.get(&script.target_column).copied().unwrap_or_default(),
        )
    }).collect();
    let calculate = |scripts: &[FormTableScript], row_data| kompress_app::scripts::calculate_script_field_updates(
        &form_state.table_name,
        scripts,
        row_data,
        &form_state.script_dependency_cache,
        &form_state.table_column_types,
        &form_state.table_column_currencies,
        &rounding,
    )
    .map_err(|error| error.to_string());
    let (pinned, active): (Vec<_>, Vec<_>) = scripts.into_iter().partition(|script| {
        !script.enforcement.is_strict() && form_state.value_overrides.contains_key(&script.target_column)
    });
    let mut row_data = form_state.script_row_data()?;
    let updates = calculate(&active, row_data.clone())?;
    row_data.extend(updates.clone());
    for script in pinned {
        let expected = calculate(std::slice::from_ref(&script), row_data.clone())?
            .remove(&script.target_column).unwrap_or_default();
        let column = &script.target_column;
        let Some(entry) = form_state.value_overrides.get_mut(column) else {
            continue;
        };
        entry.live_expected = Some(expected.clone());
        if entry.is_manual() && !form_state.baseline_manual.contains_key(column) {
            entry.expected = Some(expected);
        }
    }

    form_state.hidden_script_values = updates
        .iter()
        .filter(|(column, _)| !target_indices.contains_key(*column))
        .map(|(column, value)| (column.clone(), value.clone()))
        .collect();
    for (target_column, target_index) in target_indices {
        if let Some(value) = updates.get(&target_column) {
            form_state.set_field_value_with_mode(target_index, value.clone(), mark_unsaved);
        }
    }
    Ok(())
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
        FormScriptDependencyKind::ColumnAccess { column }
            if dep.target_table == current_table && dep.link_column.is_empty() => {
            column == changed_field_key
        }
        FormScriptDependencyKind::ColumnAccess { .. } | FormScriptDependencyKind::LedgerEffect { .. } => {
            dep.link_column == changed_field_key
        }
        FormScriptDependencyKind::RelatedAggregate { .. } => false,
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
    let current_table = form_state.table_name.clone();
    let all_scripts = form_state.table_scripts.clone();
    let mut pending_keys = VecDeque::from([changed_field.data_key.clone()]);
    let mut visited_keys = HashSet::new();
    let mut cleared_targets = HashSet::from([changed_field_index]);
    let mut invalidated = false;

    while let Some(changed_key) = pending_keys.pop_front() {
        if !visited_keys.insert(changed_key.clone()) {
            continue;
        }

        for source in &form_state.linked_value_sources {
            if source.link_column == changed_key {
                pending_keys.extend(source.columns.iter()
                    .filter(|column| !form_state.value_overrides.get(&column.output).is_some_and(|entry| entry.is_manual()))
                    .map(|column| column.output.clone()));
            }
        }
        for script in &all_scripts {
            if !script_depends_on_field(script, &current_table, &changed_key) {
                continue;
            }
            if !script.enforcement.is_strict()
                && form_state.value_overrides.get(&script.target_column).is_some_and(|entry| entry.is_manual())
            {
                continue;
            }

            if script.client_evaluable {
                // A hidden target has nothing to clear, but its dependents still do.
                if let Some(&target_index) = target_index_by_key.get(&script.target_column) {
                    if !cleared_targets.insert(target_index) {
                        continue;
                    }

                    form_state.set_field_value_with_mode(target_index, String::new(), false);
                    invalidated = true;
                }
            }
            if form_state.value_overrides.remove(&script.target_column).is_some() {
                invalidated = true;
            }
            pending_keys.push_back(script.target_column.clone());
        }
    }
    if invalidated {
        form_state.invalidate_pending_computed_recompute();
    }
}

#[cfg(test)]
pub fn compute_script_field_updates(
    mut form_state: FormState,
) -> (Vec<(usize, String)>, Option<String>) {
    collect_script_field_updates(&mut form_state)
}

pub(crate) fn collect_script_field_updates(
    form_state: &mut FormState,
) -> (Vec<(usize, String)>, Option<String>) {
    if form_state.table_scripts.is_empty() {
        return (Vec::new(), None);
    }

    if let Err(error) = recompute_script_fields(form_state, false) {
        return (Vec::new(), Some(error));
    }

    let values = form_state
        .fields
        .iter()
        .enumerate()
        .filter(|(index, field)| {
            form_state.table_scripts.iter().any(|script| {
                script.client_evaluable && script.target_column == field.data_key
            }) && !form_state.is_reference_display(*index)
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
    let outcome = match refresh_linked_context(&mut grpc_client, &mut form_state).await {
        Ok(linked_values) => {
            let (values, error) = collect_script_field_updates(&mut form_state);
            match error {
                Some(error) => Err(error),
                None => Ok(ComputedFieldApplication {
                    record_revision: None,
                    value_overrides: form_state.value_overrides,
                    hidden_script_values: form_state.hidden_script_values,
                    linked_values,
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
