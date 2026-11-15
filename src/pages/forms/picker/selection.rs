pub async fn apply_last_picker_filter(
    app_state: &mut AppState,
    grpc_client: &mut GrpcClient,
    path: &str,
) -> Result<()> {
    let (filter, record_id, offset) = app_state.picker_filter_queries.get(path).cloned()
        .context("Select a current-table picker search result before using :filter")?;
    let mut next = app_state.form_state_for_path_ref(path).cloned()
        .context("Current form state was not found")?;
    if next.is_search {
        anyhow::bail!("Select a search result before using :filter");
    }
    crate::services::ui_service::UiService::apply_form_filter(
        grpc_client, &mut next, filter,
        crate::services::ui_service::FormFilterInitialPosition::Selected { record_id, offset },
    ).await?;
    app_state.cache_form_draft_for_path(path);
    *app_state.form_state_for_path(path).context("Current form disappeared")? = next;
    app_state.apply_form_draft_for_current_row(path);
    crate::pages::forms::cursor::apply_navigation_cursor(app_state, path);
    let _ = runtime::schedule_full_computed_refresh(grpc_client, app_state, path);
    Ok(())
}

pub fn selected_hit_target(picker: &PickerData) -> Option<(String, i64)> {
    let entry = picker.selected_entry()?;
    let table_name = entry
        .fields
        .iter()
        .find(|field| field.key == "table")
        .map(|field| field.value.clone())?;
    let record_id = entry
        .fields
        .iter()
        .find(|field| field.key == "record_id")
        .and_then(|field| field.value.parse::<i64>().ok())?;
    Some((table_name, record_id))
}

pub fn selected_hit_filter_offset(picker: &PickerData) -> Option<u64> {
    picker
        .selected_entry()?
        .fields
        .iter()
        .find(|field| field.key == "filter_offset")
        .and_then(|field| field.value.parse::<u64>().ok())
}

pub fn active_filter_from_current_table_picker(
    app_state: &AppState,
    picker: &PickerData,
) -> Option<crate::pages::forms::FormFilter> {
    let form_picker = picker.form_mode_ref()?;
    if form_picker.search_scope != FormPickerSearchScope::CurrentTable {
        return None;
    }
    let context = build_form_picker_query_context(
        app_state,
        &form_picker.path,
        &form_picker.available_columns,
    );
    let mut parsed = parse_form_picker_query(&picker.input_ref().text(), &context);
    apply_picker_field_filters(&mut parsed, &form_picker.field_filters);
    apply_default_order(&mut parsed, form_picker.default_order_by.as_deref());
    if parsed.order_error.is_some()
        || parsed.target_column.is_some()
        || parsed
            .table_filter
            .as_deref()
            .is_some_and(|table| table != form_picker.table_name)
        || parsed.free_query.trim().is_empty() && parsed.must.is_empty()
            && form_picker.linked.is_empty() && form_picker.children.is_empty()
    {
        return None;
    }

    Some(crate::pages::forms::FormFilter {
        linked: form_picker.linked.clone(),
        children: form_picker.children.clone(),
        free_query: parsed.free_query,
        constraints: parsed.must,
        order: Some(parsed.order.into_proto()),
        locked_values: HashMap::new(),
    })
}

pub fn selected_target_option(picker: &PickerData) -> Option<String> {
    let entry = picker.selected_entry()?;
    entry
        .fields
        .iter()
        .find(|field| field.key == "kind")
        .filter(|field| field.value == "target_option")?;
    entry
        .fields
        .iter()
        .find(|field| field.key == "target")
        .map(|field| field.value.clone())
}

pub fn selected_order_by_option(picker: &PickerData) -> Option<String> {
    let entry = picker.selected_entry()?;
    entry
        .fields
        .iter()
        .find(|field| field.key == "kind")
        .filter(|field| field.value == "order_by_option")?;
    entry
        .fields
        .iter()
        .find(|field| field.key == "order_by")
        .map(|field| field.value.clone())
}

pub fn complete_order_by_query(query: &str, order_by: &str) -> String {
    let tokens = query.split_whitespace().collect::<Vec<_>>();
    let Some(order_index) = tokens.iter().position(|token| *token == "%order_by") else {
        return format!("%order_by {}", order_by);
    };

    let mut completed = tokens[..=order_index]
        .iter()
        .map(|token| (*token).to_string())
        .collect::<Vec<_>>();
    completed.extend(order_by.split_whitespace().map(str::to_string));
    completed.extend(
        tokens[order_index + 1..]
            .iter()
            .skip_while(|token| !token.starts_with('%'))
            .map(|token| (*token).to_string()),
    );
    format!("{} ", completed.join(" "))
}

pub fn selected_target_row(picker: &PickerData) -> Option<(String, i64, String, Vec<String>)> {
    if !target_scope_is_active(&picker.input_ref().text()) {
        return None;
    }

    let entry = picker.selected_entry()?;
    let target_column = entry
        .fields
        .iter()
        .find(|field| field.key == "target")
        .map(|field| field.value.clone())?;
    let record_id = entry
        .fields
        .iter()
        .find(|field| field.key == "record_id")
        .and_then(|field| field.value.parse::<i64>().ok())?;
    let row_display_values = entry
        .fields
        .iter()
        .find(|field| field.key == "row_display_values")
        .and_then(|field| serde_json::from_str(&field.value).ok())
        .unwrap_or_default();

    Some((
        target_column,
        record_id,
        entry.label.clone(),
        row_display_values,
    ))
}

pub fn selected_target_column_option(picker: &PickerData) -> Option<(String, String)> {
    let entry = picker.selected_entry()?;
    entry
        .fields
        .iter()
        .find(|field| field.key == "kind")
        .filter(|field| field.value == "target_column_option")?;
    let target = entry
        .fields
        .iter()
        .find(|field| field.key == "target")
        .map(|field| field.value.clone())?;
    let column = entry
        .fields
        .iter()
        .find(|field| field.key == "column")
        .map(|field| field.value.clone())?;

    Some((target, column))
}

pub async fn apply_pending_selection(
    app_state: &mut AppState,
    grpc_client: &mut GrpcClient,
    path: &str,
) -> Result<Option<String>> {
    let Some(selection) = app_state.pending_form_picker_selection.clone() else {
        return Ok(None);
    };
    if selection.path != path {
        return Ok(None);
    }

    app_state.cache_form_draft_for_path(path);
    let message = match selection.target {
        PendingFormTarget::Record(record_id) => {
            load_selected_record(app_state, grpc_client, path, record_id).await?
        }
        PendingFormTarget::NewEntry => {
            let (profile_name, table_name) = app_state
                .form_state_for_path(path)
                .map(|form_state| {
                    form_state.begin_new_row();
                    (
                        form_state.profile_name.clone(),
                        form_state.table_name.clone(),
                    )
                })
                .context("Form state not found for new entry navigation")?;
            app_state.apply_form_draft_for_current_row(path);
            let _ = runtime::schedule_full_computed_refresh(grpc_client, app_state, path);
            crate::tr!(
                "status-goto-definition-new",
                "table" => format!("{profile_name}/{table_name}")
            )
        }
        PendingFormTarget::PrefilledNewEntry(values) => {
            let (profile_name, table_name) = app_state
                .form_state_for_path(path)
                .map(|form_state| {
                    // The caller's values are written after `begin_new_row`, so an
                    // explicit prefill wins over anything a new row carries by rule.
                    form_state.begin_new_row();
                    for (data_key, value) in values {
                        if let Some(field_index) = form_state
                            .fields
                            .iter()
                            .position(|field| field.data_key == data_key)
                        {
                            form_state.set_field_value_with_mode(field_index, value, true);
                        }
                    }
                    (
                        form_state.profile_name.clone(),
                        form_state.table_name.clone(),
                    )
                })
                .context("Form state not found for prefilled new entry navigation")?;
            let _ = runtime::schedule_full_computed_refresh(grpc_client, app_state, path);
            crate::tr!(
                "status-goto-definition-new",
                "table" => format!("{profile_name}/{table_name}")
            )
        }
        PendingFormTarget::CarryNewEntry { filter, mappings, sources } => {
            let mut next = app_state.form_state_for_path_ref(path).cloned()
                .context("Carry destination form is not loaded")?;
            if let Some(filter) = filter {
                crate::services::ui_service::UiService::apply_form_filter(
                    grpc_client, &mut next, filter,
                    crate::services::ui_service::FormFilterInitialPosition::NewEntry,
                ).await?;
            } else {
                if next.active_filter.take().is_some() {
                    crate::services::ui_service::UiService::load_last_table_data(grpc_client, &mut next).await?;
                }
                next.begin_new_row();
            }
            next.apply_carry_mappings(&mappings, &sources).map_err(anyhow::Error::msg)?;
            *app_state.form_state_for_path(path).context("Carry destination disappeared")? = next;
            app_state.apply_form_draft_for_current_row(path);
            if let Some(form) = app_state.form_state_for_path(path) {
                crate::pages::forms::logic::hydrate_link_display(grpc_client, form).await;
            }
            let _ = runtime::schedule_full_computed_refresh(grpc_client, app_state, path);
            format!("New entry in {path}; save the row when ready.")
        }
        PendingFormTarget::FilteredNewEntry { filter, values } => {
            let mut next = app_state.form_state_for_path_ref(path).cloned()
                .context("Form state not found for child entry navigation")?;
            crate::services::ui_service::UiService::apply_form_filter(
                grpc_client,
                &mut next,
                filter,
                crate::services::ui_service::FormFilterInitialPosition::NewEntry,
            )
            .await?;
            next.apply_child_carry_values(&values).map_err(anyhow::Error::msg)?;
            *app_state.form_state_for_path(path).context("Child form state disappeared")? = next;
            app_state.apply_form_draft_for_current_row(path);
            if let Some(form_state) = app_state.form_state_for_path(path) {
                crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
            }
            let _ = runtime::schedule_full_computed_refresh(grpc_client, app_state, path);
            crate::tr!("status-goto-definition-new", "table" => path.to_string())
        }
    };
    crate::pages::forms::cursor::apply_navigation_cursor(app_state, path);
    app_state.pending_form_picker_selection = None;
    Ok(Some(message))
}

pub async fn load_selected_record(
    app_state: &mut AppState,
    grpc_client: &mut GrpcClient,
    path: &str,
    record_id: i64,
) -> Result<String> {
    if app_state.form_state_for_path_ref(path).is_some_and(|form| form.is_search) {
        anyhow::bail!("Use the picker to open a result from the search buffer");
    }
    let (profile_name, table_name) = app_state
        .form_state_for_path_ref(path)
        .map(|form_state| {
            (
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
            )
        })
        .context("Form state not found for picker selection")?;

    if let Some(form_state) = app_state.form_state_for_path(path) {
        crate::services::ui_service::UiService::load_table_data_by_record_id(
            grpc_client,
            form_state,
            record_id,
        )
        .await
        .with_context(|| {
            format!(
                "Failed to load search result {} for table {}.{}",
                record_id, profile_name, table_name
            )
        })?;
    }

    app_state.apply_form_draft_for_current_row(path);
    let _ = runtime::schedule_full_computed_refresh(grpc_client, app_state, path);

    Ok(format!(
        "Loaded search result ID {} for {}.{}",
        record_id, profile_name, table_name
    ))
}

pub fn set_pending_selection(app_state: &mut AppState, path: String, record_id: i64) {
    app_state.pending_form_picker_selection = Some(PendingFormPickerSelection {
        path,
        target: PendingFormTarget::Record(record_id),
    });
}

pub fn set_pending_new_entry(app_state: &mut AppState, path: String) {
    app_state.pending_form_picker_selection = Some(PendingFormPickerSelection {
        path,
        target: PendingFormTarget::NewEntry,
    });
}

pub fn set_pending_prefilled_new_entry(
    app_state: &mut AppState,
    path: String,
    values: HashMap<String, String>,
) {
    app_state.pending_form_picker_selection = Some(PendingFormPickerSelection {
        path,
        target: PendingFormTarget::PrefilledNewEntry(values),
    });
}

pub fn set_pending_filtered_new_entry(
    app_state: &mut AppState,
    path: String,
    filter: crate::pages::forms::FormFilter,
    values: HashMap<String, String>,
) {
    app_state.pending_form_picker_selection = Some(PendingFormPickerSelection {
        path,
        target: PendingFormTarget::FilteredNewEntry { filter, values },
    });
}
