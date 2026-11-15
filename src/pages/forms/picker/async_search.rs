pub fn schedule_active_form_picker_search(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    picker: &mut PickerData,
) {
    crate::pages::forms::search::remember_picker(app_state, picker);
    let query = picker.input.text().to_string();
    let entries_are_present = !picker.rows.entries().is_empty();
    let Some(form_picker) = picker.form_mode_ref() else {
        return;
    };
    let field_filters = form_picker.field_filters.clone();
    let available_columns = form_picker.available_columns.clone();
    let linked = form_picker.linked.clone();
    let children = form_picker.children.clone();
    let path = form_picker.path.clone();
    let profile_name = form_picker.profile_name.clone();
    let current_table_name = form_picker.table_name.clone();
    let search_scope = form_picker.search_scope;
    let default_order_by = form_picker.default_order_by.clone();
    let last_dispatched_query = form_picker.last_dispatched_query.clone();
    let loading = form_picker.loading;
    let next_request_id = next_form_picker_request_id();

    if loading && last_dispatched_query == query {
        return;
    }

    if !loading && last_dispatched_query == query && entries_are_present {
        return;
    }

    let query_context = build_form_picker_query_context(app_state, &path, &available_columns);
    let target_columns = active_target_column_display_names(&query, &query_context);
    let scopes = form_picker_scopes(search_scope, &target_columns);
    picker.set_scopes(scopes.clone());
    if target_column_scope_suggestion_only(&query) {
        picker.set_suggestion_scopes(Some(form_picker_column_suggestion_scopes()));
    } else {
        picker.clear_suggestion_scopes();
    }

    if order_by_scope_needs_options(&query) {
        if let Some(form_picker) = picker.form_mode_mut() {
            form_picker.request_id = next_request_id;
            form_picker.last_dispatched_query = query.clone();
            form_picker.loading = false;
        }
        picker.set_entries(build_order_by_picker_entries(&query, &query_context));
        picker.empty_preview = crate::tr!("picker-select-order");
        return;
    }

    if query_matches_existing_row_option_prefix(&query, picker) {
        if let Some(form_picker) = picker.form_mode_mut() {
            form_picker.request_id = next_request_id;
            form_picker.last_dispatched_query = query;
            form_picker.loading = false;
        }
        picker.empty_preview = crate::tr!("picker-select-row");
        return;
    }

    let mut parsed_query = parse_form_picker_query(&query, &query_context);
    if let Some(form) = app_state.form_state_for_path_ref(&path)
        && let Some(field) = parsed_query.target_column.as_ref().and_then(|name| form.fields.iter().position(|field| &field.data_key == name))
    {
        parsed_query.must.extend(form.rate_picker_constraints(field));
    }
    apply_picker_field_filters(&mut parsed_query, &field_filters);
    apply_default_order(&mut parsed_query, default_order_by.as_deref());
    if let Some(error) = parsed_query.order_error.as_deref() {
        if let Some(form_picker) = picker.form_mode_mut() {
            form_picker.request_id = next_request_id;
            form_picker.last_dispatched_query = query;
            form_picker.loading = false;
        }
        picker.set_entries(Vec::new());
        picker.empty_preview = error.to_string();
        app_state.interaction.command_message = error.to_string();
        return;
    }
    if target_scope_is_active(&query) && parsed_query.target_column.is_none() {
        if let Some(form_picker) = picker.form_mode_mut() {
            form_picker.last_dispatched_query = query;
            form_picker.loading = false;
        }
        picker.set_entries(build_target_picker_entries(&query_context));
        picker.empty_preview = crate::tr!("picker-no-reference-targets");
        return;
    }
    if target_column_scope_needs_options(&query) {
        if target_columns.is_empty()
            || target_schema_is_missing(app_state, &profile_name, &query, &query_context)
        {
            let _ =
                runtime::schedule_profile_schema_hydration(grpc_client, app_state, &profile_name);
        }
        if let Some(form_picker) = picker.form_mode_mut() {
            form_picker.last_dispatched_query = query;
            form_picker.loading = false;
        }
        picker.set_entries(build_target_column_picker_entries(
            parsed_query.target_column.as_deref(),
            &target_columns,
        ));
        picker.empty_preview = crate::tr!("picker-no-target-columns");
        return;
    }

    let effective_table_filter = parsed_query
        .table_filter
        .clone()
        .or_else(|| match search_scope {
            FormPickerSearchScope::CurrentTable => Some(current_table_name.clone()),
            FormPickerSearchScope::ProfileWide => None,
        });
    let should_query = !parsed_query.free_query.trim().is_empty()
        || !parsed_query.must.is_empty()
        || effective_table_filter.is_some();

    if !should_query {
        if let Some(form_picker) = picker.form_mode_mut() {
            form_picker.last_dispatched_query = query;
            form_picker.loading = false;
        }
        picker.set_entries(Vec::new());
        picker.empty_preview = crate::tr!("picker-type-to-search");
        return;
    }

    if let Some(form_picker) = picker.form_mode_mut() {
        form_picker.request_id = next_request_id;
        form_picker.last_dispatched_query = query.clone();
        form_picker.loading = true;
        form_picker.loaded_count = 0;
        form_picker.has_more_latest_rows = false;
        form_picker.has_more_search_rows = false;
    }
    let request_id = next_request_id;
    picker.set_entries(Vec::new());
    picker.empty_preview = crate::tr!("picker-loading-rows");

    let sender = app_state.forms_runtime.picker_result_sender.clone();
    let mut grpc_client = grpc_client.clone();
    let target_column = parsed_query.target_column.clone();
    let target_id_query = parsed_query.target_id_query;
    let column_filters = parsed_query.column_filters.clone();
    let position_order = parsed_query.order.is_position_order();
    let order_value = parsed_query.order.query_value();
    let order = parsed_query.order.clone().into_proto();
    let position_query = if field_filters.is_empty() && linked.is_empty() && children.is_empty() { parse_form_row_command(&query, false) } else { None };
    let query_has_input =
        !parsed_query.free_query.trim().is_empty() || !parsed_query.must.is_empty()
            || !linked.is_empty() || !children.is_empty();
    let latest_rows_page = position_query.is_none()
        && !query_has_input
        && matches!(search_scope, FormPickerSearchScope::CurrentTable);
    let requested_limit = if query_has_input {
        FORM_PICKER_SEARCH_RESULT_LIMIT
    } else {
        FORM_PICKER_DB_PAGE_LIMIT
    };
    let current_table_name_for_position = current_table_name.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let result = if let Some(position) = position_query {
            perform_form_picker_position_lookup(
                &mut grpc_client,
                profile_name,
                current_table_name_for_position,
                position,
            )
            .await
        } else {
            perform_form_picker_search(
                &mut grpc_client,
                profile_name,
                effective_table_filter,
                parsed_query,
                linked,
                children,
                requested_limit,
                Some(0),
                order,
            )
            .await
        }
        .map_err(|error| error.to_string());
        let _ = sender.send(AsyncFormPickerResult {
            path,
            request_id,
            target_column,
            target_id_query,
            column_filters,
            append: false,
            offset: 0,
            requested_limit,
            latest_rows_page,
            search_results_page: query_has_input,
            position_order,
            order_value,
            result,
        });
    });
}

pub fn schedule_form_picker_fetch_more_if_needed(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    picker: &mut PickerData,
) {
    let query = picker.input.text().to_string();
    let query_has_text = !query.trim().is_empty();

    let loaded_entries = picker.rows.entries().len();
    if loaded_entries == 0 {
        return;
    }

    let Some(form_picker) = picker.form_mode_ref() else {
        return;
    };
    if !matches!(
        form_picker.search_scope,
        FormPickerSearchScope::CurrentTable
    ) || form_picker.loading
    {
        return;
    }

    let linked = form_picker.linked.clone();
    let children = form_picker.children.clone();
    let path = form_picker.path.clone();
    let profile_name = form_picker.profile_name.clone();
    let table_name = form_picker.table_name.clone();
    let available_columns = form_picker.available_columns.clone();
    let search_scope = form_picker.search_scope;
    let default_order_by = form_picker.default_order_by.clone();
    let query_context = build_form_picker_query_context(app_state, &path, &available_columns);
    let mut parsed_query = parse_form_picker_query(&query, &query_context);
    if let Some(form) = app_state.form_state_for_path_ref(&path)
        && let Some(field) = parsed_query.target_column.as_ref().and_then(|name| form.fields.iter().position(|field| &field.data_key == name))
    {
        parsed_query.must.extend(form.rate_picker_constraints(field));
    }
    apply_picker_field_filters(&mut parsed_query, &form_picker.field_filters);
    apply_default_order(&mut parsed_query, default_order_by.as_deref());
    if parsed_query.order_error.is_some() {
        return;
    }
    if target_scope_is_active(&query) && parsed_query.target_column.is_none() {
        return;
    }
    if target_column_scope_needs_options(&query) {
        return;
    }

    let query_has_input =
        !parsed_query.free_query.trim().is_empty() || !parsed_query.must.is_empty()
            || !linked.is_empty() || !children.is_empty();
    if query_has_text && !query_has_input && !parsed_query.order_explicit {
        return;
    }

    let fetch_more_threshold = if query_has_input {
        FORM_PICKER_SEARCH_FETCH_MORE_THRESHOLD
    } else {
        FORM_PICKER_DB_FETCH_MORE_THRESHOLD
    };
    let selected_index = picker.rows.selected_visible_index().unwrap_or(0);
    if selected_index + fetch_more_threshold < loaded_entries {
        return;
    }

    if query_has_input {
        if !form_picker.has_more_search_rows {
            return;
        }
    } else if !form_picker.has_more_latest_rows {
        return;
    }

    let effective_table_filter = parsed_query
        .table_filter
        .clone()
        .or_else(|| match search_scope {
            FormPickerSearchScope::CurrentTable => Some(table_name.clone()),
            FormPickerSearchScope::ProfileWide => None,
        });
    let requested_limit = if query_has_input {
        FORM_PICKER_SEARCH_RESULT_LIMIT
    } else {
        FORM_PICKER_DB_PAGE_LIMIT
    };
    let target_column = parsed_query.target_column.clone();
    let target_id_query = parsed_query.target_id_query;
    let column_filters = parsed_query.column_filters.clone();
    let position_order = parsed_query.order.is_position_order();
    let order_value = parsed_query.order.query_value();
    let order = parsed_query.order.clone().into_proto();
    let request_id = next_form_picker_request_id();
    let offset = u32::try_from(form_picker.loaded_count).unwrap_or(u32::MAX);

    if let Some(form_picker) = picker.form_mode_mut() {
        form_picker.request_id = request_id;
        form_picker.last_dispatched_query = query;
        form_picker.loading = true;
    }

    let sender = app_state.forms_runtime.picker_result_sender.clone();
    let mut grpc_client = grpc_client.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let result = perform_form_picker_search(
            &mut grpc_client,
            profile_name,
            effective_table_filter,
            parsed_query,
            linked,
            children,
            requested_limit,
            Some(offset),
            order,
        )
        .await
        .map_err(|error| error.to_string());

        let _ = sender.send(AsyncFormPickerResult {
            path,
            request_id,
            target_column,
            target_id_query,
            column_filters,
            append: true,
            offset,
            requested_limit,
            latest_rows_page: !query_has_input,
            search_results_page: query_has_input,
            position_order,
            order_value,
            result,
        });
    });
}

pub fn apply_pending_picker_results(
    app_state: &mut AppState,
    router: &crate::navigation::Router,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) -> bool {
    let mut needs_redraw = false;

    while let Ok(result) = app_state.forms_runtime.picker_result_receiver.try_recv() {
        app_state.forms_runtime.finish_job();
        let mut clear_overlay = false;
        let updated = orchestrator
            .with_picker_mut(|picker| {
                let Some(form_picker) = picker.form_mode_ref() else {
                    return false;
                };
                if form_picker.path != result.path || form_picker.request_id != result.request_id {
                    return false;
                }

                let search_scope = form_picker.search_scope;
                let available_columns = form_picker.available_columns.clone();
                if let Some(form_picker) = picker.form_mode_mut() {
                    form_picker.loading = false;
                }
                let columns_by_table =
                    build_form_picker_query_context(app_state, &result.path, &available_columns)
                        .columns_by_table;
                match result.result {
                    Ok(hits) => {
                        let received_len = hits.len();
                        let hits = if let Some(form) = app_state.form_state_for_path_ref(&result.path)
                            && let Some(field) = result.target_column.as_ref().and_then(|name| form.fields.iter().position(|field| &field.data_key == name))
                        {
                            hits.into_iter().filter(|hit| form.rate_hit_allowed(field, hit)).collect()
                        } else { hits };
                        let current_table_name = app_state
                            .form_state_for_path_ref(&result.path)
                            .map(|form_state| form_state.table_name.clone());
                        let entries = current_table_name
                            .as_deref()
                            .map(|table_name| {
                                build_picker_entries(
                                    table_name,
                                    search_scope,
                                    result.target_column.as_deref(),
                                    result.target_id_query,
                                    &result.column_filters,
                                    &columns_by_table,
                                    &hits,
                                    result.position_order,
                                    &result.order_value,
                                    result.offset,
                                )
                            })
                            .unwrap_or_default();
                        if result.append {
                            let mut combined = picker.rows.entries().to_vec();
                            combined.extend(entries);
                            picker.set_entries(combined);
                        } else {
                            picker.set_entries(entries);
                        }
                        if let Some(form_picker) = picker.form_mode_mut() {
                            form_picker.loaded_count =
                                if result.latest_rows_page || result.search_results_page {
                                    result.offset as usize + received_len
                                } else {
                                    0
                                };
                            form_picker.has_more_latest_rows = result.latest_rows_page
                                && received_len == result.requested_limit as usize;
                            form_picker.has_more_search_rows = result.search_results_page
                                && received_len == result.requested_limit as usize;
                        }
                        picker.empty_preview = if hits.is_empty() {
                            crate::tr!("picker-no-rows")
                        } else {
                            crate::tr!("picker-select-row")
                        };
                    }
                    Err(error) => {
                        if let Some(form_picker) = picker.form_mode_mut() {
                            form_picker.has_more_latest_rows = false;
                            form_picker.has_more_search_rows = false;
                        }
                        if !result.append {
                            picker.set_entries(Vec::new());
                        }
                        picker.empty_preview =
                            crate::tr!("picker-search-failed", "error" => error.to_string());
                        app_state.interaction.command_message =
                            crate::tr!("picker-search-failed2", "error" => error.to_string());
                    }
                }

                clear_overlay = !matches!(router.current, crate::navigation::Page::Form(_));
                true
            })
            .unwrap_or(false);

        if !updated {
            continue;
        }

        if clear_overlay {
            orchestrator.apply_client_focus_intent(crate::focus_manager::FocusIntent::ClearOverlay);
        }

        needs_redraw = true;
    }

    needs_redraw
}
