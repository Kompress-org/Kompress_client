#[derive(Debug, Clone)]
struct AdminRowSearchQuery {
    column_query: Option<String>,
    data_query: String,
}

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
struct ColumnSearchTarget {
    table_name: String,
    column_name: String,
}

pub fn schedule_admin_object_picker_row_search(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    picker: &mut PickerData,
) {
    let query = picker.input.text().to_string();
    let Some(mode) = picker.admin_object_mode_ref() else {
        return;
    };

    let profile_name = mode.profile_name.clone();
    let table_entries = admin_object_table_entries_for_query(mode, &query);
    let request_id = mode.request_id.wrapping_add(1);
    let loading = mode.loading;
    let showing_rows = mode.showing_rows;
    let last_dispatched_query = mode.last_dispatched_query.clone();

    let Some(row_query) = parse_admin_row_search_query(&query) else {
        if showing_rows || picker.rows.entries() != table_entries {
            if let Some(mode) = picker.admin_object_mode_mut() {
                mode.loading = false;
                mode.showing_rows = false;
                mode.last_dispatched_query = query;
            }
            picker.set_entries(table_entries);
        }
        return;
    };

    if loading && last_dispatched_query == query {
        return;
    }
    if !loading && showing_rows && last_dispatched_query == query {
        return;
    }

    let targets =
        resolve_column_search_targets(app_state, &profile_name, row_query.column_query.as_deref());
    if row_query.column_query.is_some() && targets.is_empty() {
        if let Some(mode) = picker.admin_object_mode_mut() {
            mode.loading = false;
            mode.showing_rows = true;
            mode.last_dispatched_query = query;
        }
        picker.set_entries(Vec::new());
        picker.empty_preview = crate::tr!("picker-no-columns");
        return;
    }

    if let Some(mode) = picker.admin_object_mode_mut() {
        mode.request_id = request_id;
        mode.last_dispatched_query = query;
        mode.loading = true;
        mode.showing_rows = true;
    }
    picker.set_entries(Vec::new());
    picker.empty_preview = crate::tr!("picker-loading-rows");

    let sender = app_state
        .forms_runtime
        .admin_picker_row_result_sender
        .clone();
    let mut grpc_client = grpc_client.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let result =
            perform_admin_row_search(&mut grpc_client, profile_name.clone(), row_query, targets)
                .await
                .map_err(|error| error.to_string());

        let _ = sender.send(AsyncAdminObjectPickerRowsResult {
            profile_name,
            request_id,
            result,
        });
    });
}

pub fn apply_pending_admin_picker_row_results(
    app_state: &mut AppState,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) -> bool {
    let mut needs_redraw = false;

    while let Ok(result) = app_state
        .forms_runtime
        .admin_picker_row_result_receiver
        .try_recv()
    {
        app_state.forms_runtime.finish_job();

        let updated = orchestrator
            .with_picker_mut(|picker| {
                let Some(mode) = picker.admin_object_mode_mut() else {
                    return false;
                };
                if mode.profile_name != result.profile_name || mode.request_id != result.request_id
                {
                    return false;
                }

                mode.loading = false;
                mode.showing_rows = true;

                match result.result {
                    Ok(rows) => {
                        let entries = rows
                            .iter()
                            .map(build_admin_row_picker_entry)
                            .collect::<Vec<_>>();
                        picker.set_entries(entries);
                        picker.empty_preview = if rows.is_empty() {
                            crate::tr!("picker-no-rows")
                        } else {
                            crate::tr!("picker-select-row")
                        };
                    }
                    Err(error) => {
                        picker.set_entries(Vec::new());
                        picker.empty_preview =
                            crate::tr!("status-row-search-failed", "error" => error.to_string());
                        app_state.interaction.command_message =
                            crate::tr!("status-row-search-failed", "error" => error.to_string());
                    }
                }

                true
            })
            .unwrap_or(false);

        if !updated {
            continue;
        }

        needs_redraw = true;
    }

    needs_redraw
}

async fn perform_admin_row_search(
    grpc_client: &mut GrpcClient,
    profile_name: String,
    query: AdminRowSearchQuery,
    targets: Vec<ColumnSearchTarget>,
) -> anyhow::Result<Vec<AdminObjectPickerRowHit>> {
    if query.column_query.is_none() {
        let response = grpc_client
            .search(
                profile_name,
                None,
                query.data_query,
                Vec::new(),
                Some(ADMIN_PICKER_ROW_RESULT_LIMIT),
                None,
                None,
            )
            .await?;

        return Ok(response
            .hits
            .into_iter()
            .map(|hit| AdminObjectPickerRowHit {
                hit,
                matched_column: None,
            })
            .collect());
    }

    let mut columns_by_name: HashMap<String, HashSet<String>> = HashMap::new();
    for target in targets {
        columns_by_name
            .entry(target.column_name)
            .or_default()
            .insert(target.table_name);
    }

    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for (column_name, table_names) in columns_by_name {
        let response = grpc_client
            .search(
                profile_name.clone(),
                None,
                String::new(),
                vec![ColumnConstraint {
                    column: column_name.clone(),
                    query: query.data_query.clone(),
                    mode: MatchMode::Fuzzy as i32,
                }],
                Some(ADMIN_PICKER_ROW_RESULT_LIMIT),
                None,
                None,
            )
            .await?;

        for hit in response.hits {
            if !table_names.contains(&hit.table_name) {
                continue;
            }

            let key = (hit.table_name.clone(), hit.id);
            if seen.insert(key) {
                rows.push(AdminObjectPickerRowHit {
                    hit,
                    matched_column: Some(column_name.clone()),
                });
            }
        }
    }

    rows.sort_by(|left, right| right.hit.score.total_cmp(&left.hit.score));
    rows.truncate(ADMIN_PICKER_ROW_RESULT_LIMIT as usize);
    Ok(rows)
}

fn parse_admin_row_search_query(query: &str) -> Option<AdminRowSearchQuery> {
    let parsed = parse_picker_command_query_with_specs(
        query,
        &[
            PickerCommandSpec::new("column", PickerCommandArgument::Required).with_aliases(["col"]),
            PickerCommandSpec::new("data", PickerCommandArgument::None),
        ],
    );
    let mut column_query = None;
    let mut data_tokens: Vec<String> = Vec::new();
    let mut default_tokens: Vec<String> = Vec::new();

    for clause in parsed.clauses() {
        if clause.is_command(&["column", "col"]) {
            if let Some(column) = clause.argument() {
                column_query = Some(column.to_string());
                data_tokens.extend(clause.selection_query().iter().cloned());
            }
            continue;
        }

        if clause.is_command(&["data"]) {
            data_tokens.extend(clause.terms().into_iter().map(str::to_string));
            continue;
        }

        if let Some(command) = clause.command() {
            default_tokens.push(format!("%{}", command));
        }
        default_tokens.extend(clause.terms().into_iter().map(str::to_string));
    }

    if data_tokens.is_empty() && column_query.is_some() {
        data_tokens.extend(default_tokens);
    }

    let data_query = data_tokens.join(" ").trim().to_string();
    if data_query.is_empty() {
        return None;
    }

    Some(AdminRowSearchQuery {
        column_query,
        data_query,
    })
}

fn resolve_column_search_targets(
    app_state: &AppState,
    profile_name: &str,
    column_query: Option<&str>,
) -> Vec<ColumnSearchTarget> {
    let tables = app_state
        .table_catalog
        .as_ref()
        .filter(|catalog| catalog.scope.profile_name() == profile_name)
        .map(|catalog| catalog.tables.as_slice())
        .or_else(|| {
            app_state
                .profile_tree
                .profiles
                .iter()
                .find(|profile| profile.name == profile_name)
                .map(|profile| profile.tables.as_slice())
        });
    let Some(tables) = tables
    else {
        return Vec::new();
    };

    let normalized_query = column_query.map(|query| query.to_ascii_lowercase());
    let mut targets = Vec::new();
    for table in tables {
        let cache_key = table_key(profile_name, &table.name);
        let Some(structure) = app_state.schema_cache.get(&cache_key) else {
            continue;
        };

        for column in &structure.columns {
            if is_system_column(&column.name) {
                continue;
            }

            let matches_query = normalized_query.as_ref().is_none_or(|query| {
                let column_name = column.name.to_ascii_lowercase();
                column_name.contains(query) || query.contains(&column_name)
            });

            if matches_query {
                targets.push(ColumnSearchTarget {
                    table_name: table.name.clone(),
                    column_name: column.name.clone(),
                });
            }
        }
    }

    targets
}

fn build_admin_row_picker_entry(row: &AdminObjectPickerRowHit) -> PickerEntry {
    let content = parse_row_content(&row.hit);
    let display = row_display_name(&row.hit);
    let label = format!("{}: {}", row.hit.table_name, display);
    let aggregate = content
        .iter()
        .filter(|(key, _)| {
            !matches!(
                key.as_str(),
                "id" | "deleted" | "created_at" | "row_revision"
            )
        })
        .map(|(_, value)| value.clone())
        .collect::<Vec<_>>()
        .join(" ");
    let column_search_text = row
        .matched_column
        .as_ref()
        .map(|column| format!("{} {}", column, aggregate))
        .unwrap_or_else(|| aggregate.clone());

    let mut preview_lines = vec![
        format!("table {}", row.hit.table_name),
        format!("id    {}", row.hit.id),
    ];
    if let Some(column) = &row.matched_column {
        preview_lines.push(format!("match  {}", column));
    }
    if row.hit.score > 0.0 {
        preview_lines.push(format!("score {:.3}", row.hit.score));
    }
    preview_lines.push(String::new());
    preview_lines.push("data".to_string());
    if content.is_empty() {
        preview_lines.push("  (empty)".to_string());
    } else {
        let mut ordered = content.into_iter().collect::<Vec<_>>();
        ordered.sort_by(|left, right| left.0.cmp(&right.0));
        preview_lines.extend(
            ordered
                .into_iter()
                .map(|(key, value)| format!("  {} : {}", key, value)),
        );
    }

    PickerEntry::new(label, preview_lines).with_fields(vec![
        PickerField::new("kind", "row"),
        PickerField::new("record_id", row.hit.id.to_string()),
        PickerField::new("table", &row.hit.table_name),
        PickerField::new("column", column_search_text),
        PickerField::new("data", aggregate),
    ])
}

fn parse_row_content(hit: &Hit) -> HashMap<String, String> {
    serde_json::from_str::<HashMap<String, serde_json::Value>>(&hit.content_json)
        .map(|content| {
            content
                .into_iter()
                .map(|(key, value)| (key, json_value_to_string(&value)))
                .collect()
        })
        .unwrap_or_default()
}

fn row_display_name(hit: &Hit) -> String {
    crate::link_display::link_display(&crate::link_display::hit_display_parts(hit), hit.id)
}

fn json_value_to_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(value) => value.clone(),
        serde_json::Value::Number(value) => value.to_string(),
        serde_json::Value::Bool(value) => value.to_string(),
        _ => String::new(),
    }
}

#[derive(Debug, Clone)]
pub struct AsyncPickerCatalogRefresh {
    pub scope: crate::table_scope::TableScope,
    pub result: Result<
        Vec<common::proto::komp_ac::table_definition::profile_tree_response::Table>,
        String,
    >,
}

/// Re-fetches the catalog; `apply_pending_picker_catalog_refreshes` applies it
/// and hydrates the schemas it lacks.
pub fn schedule_picker_catalog_refresh(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    scope: crate::table_scope::TableScope,
) {
    let sender = app_state.forms_runtime.picker_catalog_result_sender.clone();
    let catalog_profile =
        scope.catalog_profile_name(&app_state.profile_tree.shared_profile_name);
    let mut grpc_client = grpc_client.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let result = grpc_client
            .get_table_catalog(catalog_profile)
            .await
            .and_then(crate::table_scope::validate_catalog)
            .map(|catalog| catalog.tables)
            .map_err(|error| error.to_string());
        let _ = sender.send(AsyncPickerCatalogRefresh { scope, result });
    });
}

pub fn apply_pending_picker_catalog_refreshes(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) -> bool {
    let mut needs_redraw = false;

    while let Ok(update) = app_state
        .forms_runtime
        .picker_catalog_result_receiver
        .try_recv()
    {
        app_state.forms_runtime.finish_job();

        let tables = match update.result {
            Ok(tables) => tables,
            Err(error) => {
                tracing::warn!("Failed to refresh picker catalog: {error}");
                continue;
            }
        };
        if app_state.browsing_scope() != update.scope {
            continue;
        }
        let profile_name = update.scope.profile_name().to_string();
        app_state.set_table_catalog(update.scope, tables);
        crate::pages::forms::runtime::schedule_profile_schema_hydration(
            grpc_client,
            app_state,
            &profile_name,
        );
        needs_redraw |= refresh_open_picker_tables(app_state, orchestrator);
    }

    needs_redraw
}

/// Quietly swaps the open admin picker's table rows for the cached catalog's.
pub fn refresh_open_picker_tables(
    app_state: &AppState,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) -> bool {
    let Some(catalog) = app_state.table_catalog.as_ref() else {
        return false;
    };
    orchestrator
        .with_picker_mut(|picker| {
            let query = picker.input.text().to_string();
            let Some(mode) = picker.admin_object_mode_mut() else {
                return false;
            };
            if mode.profile_name != catalog.scope.profile_name() || mode.showing_rows {
                return false;
            }
            let entries = catalog_table_entries(app_state, catalog);
            if mode.table_entries == entries {
                return false;
            }
            mode.table_entries = entries;
            let visible = admin_object_table_entries_for_query(mode, &query);
            picker.set_entries(visible);
            true
        })
        .unwrap_or(false)
}
