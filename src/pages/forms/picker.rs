use crate::focus_manager::FocusManagerExt;
use crate::pages::forms::FormState;
use crate::pages::forms::runtime;
use crate::picker::{
    ClientPickerExt, FormPickerSearchScope, FormPickerState, PickerData, PickerEntry, PickerField,
    PickerScope, client_field_weights,
    query::{PickerCommandArgument, PickerCommandSpec, parse_picker_command_query_with_specs},
};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::{AppState, PendingFormPickerSelection, PendingFormTarget};
use anyhow::{Context, Result};
use common::proto::komp_ac::search::{
    ColumnConstraint, MatchMode, SearchOrder, SearchOrderDirection, search_response::Hit,
};
use serde_json::Value as JsonValue;
use std::collections::{HashMap, HashSet};

const FORM_PICKER_DB_PAGE_LIMIT: u32 = 200;
const FORM_PICKER_SEARCH_RESULT_LIMIT: u32 = 60;
const FORM_PICKER_DB_FETCH_MORE_THRESHOLD: usize = 50;
const FORM_PICKER_SEARCH_FETCH_MORE_THRESHOLD: usize = 20;
const PICKER_IGNORED_KEYS: &[&str] = &["id", "deleted", "created_at"];
const FORM_PICKER_COMPLETION_MAX_CHARS: usize = 30;
const FORM_PICKER_COMPLETION_ELLIPSIS: &str = "...";

#[derive(Debug, Clone)]
pub struct AsyncFormPickerResult {
    pub path: String,
    pub request_id: u64,
    pub target_column: Option<String>,
    pub target_id_query: bool,
    pub column_filters: Vec<String>,
    pub append: bool,
    pub offset: u32,
    pub requested_limit: u32,
    pub latest_rows_page: bool,
    pub search_results_page: bool,
    pub position_order: bool,
    pub order_value: String,
    pub result: Result<Vec<Hit>, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FormPickerOrder {
    column: String,
    direction: SearchOrderDirection,
}

impl Default for FormPickerOrder {
    fn default() -> Self {
        Self {
            column: "position".to_string(),
            direction: SearchOrderDirection::Desc,
        }
    }
}

impl FormPickerOrder {
    fn is_position_order(&self) -> bool {
        self.column.eq_ignore_ascii_case("position")
    }

    fn into_proto(self) -> SearchOrder {
        SearchOrder {
            column: self.column,
            direction: self.direction as i32,
        }
    }

    fn query_value(&self) -> String {
        let direction = match self.direction {
            SearchOrderDirection::Asc => "asc",
            SearchOrderDirection::Desc => "desc",
            SearchOrderDirection::Unspecified => unreachable!("form picker order is validated"),
        };
        format!("{} {}", self.column, direction)
    }
}

#[derive(Debug, Clone)]
struct ParsedFormPickerQuery {
    free_query: String,
    must: Vec<ColumnConstraint>,
    table_filter: Option<String>,
    target_column: Option<String>,
    target_id_query: bool,
    column_filters: Vec<String>,
    order: FormPickerOrder,
    order_error: Option<String>,
    order_explicit: bool,
}

#[derive(Debug, Clone, Default)]
struct FormPickerQueryContext {
    available_columns: Vec<String>,
    target_links: Vec<FormPickerTargetLink>,
    columns_by_table: HashMap<String, Vec<FormPickerColumnOption>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FormPickerColumnOption {
    display_name: String,
    search_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FormPickerTargetLink {
    column_name: String,
    display_name: String,
    target_table: String,
}

pub fn build_form_picker(
    path: &str,
    form_state: &FormState,
    search_scope: FormPickerSearchScope,
    default_order_by: Option<&str>,
) -> PickerData {
    let available_columns = form_state
        .fields
        .iter()
        .map(|field| field.data_key.clone())
        .collect::<Vec<_>>();

    let mut picker =
        PickerData::with_entries(Vec::new()).with_field_weights(client_field_weights());
    picker.title = Some(match search_scope {
        FormPickerSearchScope::CurrentTable => {
            crate::tr!("picker-current-table-title", "table" => form_state.table_name.clone())
        }
        FormPickerSearchScope::ProfileWide => {
            crate::tr!("picker-profile-rows-title", "profile" => form_state.profile_name.clone())
        }
    });
    picker.empty_preview = match search_scope {
        FormPickerSearchScope::CurrentTable => crate::tr!("picker-loading-latest-rows"),
        FormPickerSearchScope::ProfileWide => crate::tr!("picker-type-to-search"),
    };
    let scopes = form_picker_scopes(search_scope, &[]);
    picker.set_scopes(scopes);
    picker.set_form_mode(FormPickerState::new(
        path.to_string(),
        form_state.profile_name.clone(),
        form_state.table_name.clone(),
        search_scope,
        available_columns,
        default_order_by.map(str::trim).map(str::to_string),
    ));
    picker
}

fn form_picker_scopes(
    search_scope: FormPickerSearchScope,
    target_columns: &[String],
) -> Vec<PickerScope> {
    let mut scopes = vec![
        form_picker_column_scope(),
        PickerScope::new(
            "order_by",
            crate::tr!("picker-order-by"),
            vec!["order_by".to_string()],
        )
        .with_completion_key("order_by")
        .with_value_replacement_completion(),
        PickerScope::new(
            "data",
            crate::tr!("object-type-data"),
            vec!["data".to_string()],
        )
        .with_suppressed_value_completion(),
        PickerScope::new(
            "target",
            crate::tr!("object-type-target"),
            vec!["target".to_string()],
        )
        .with_completion_key("target")
        .with_command_argument()
        .with_suppressed_value_completion(),
    ];
    if matches!(search_scope, FormPickerSearchScope::ProfileWide) {
        scopes.push(
            PickerScope::new(
                "table",
                crate::tr!("object-type-table"),
                vec!["table".to_string()],
            )
            .with_completion_key("table")
            .with_command_argument(),
        );
    }

    let mut seen = scopes
        .iter()
        .map(|scope| scope.token.clone())
        .collect::<HashSet<_>>();
    for column in target_columns {
        if seen.insert(column.clone()) {
            scopes.push(
                PickerScope::new(
                    column.clone(),
                    crate::tr!("picker-target-column", "column" => column.clone()),
                    vec![column.clone()],
                )
                .with_completion_key(column.clone())
                .with_value_token_limit(1),
            );
        }
    }

    scopes
}

fn form_picker_column_scope() -> PickerScope {
    PickerScope::new(
        "column",
        crate::tr!("object-type-column"),
        vec!["column".to_string()],
    )
    .with_aliases(["col"])
    .with_completion_key("column")
    .with_value_token_limit(1)
}

fn form_picker_column_suggestion_scopes() -> Vec<PickerScope> {
    vec![form_picker_column_scope()]
}

fn order_by_scope_needs_options(query: &str) -> bool {
    parse_form_picker_command_query(query)
        .clauses()
        .iter()
        .find(|clause| clause.is_command(&["order_by"]))
        .is_some_and(|clause| clause.terms().len() < 2)
}

fn build_order_by_picker_entries(
    query: &str,
    context: &FormPickerQueryContext,
) -> Vec<PickerEntry> {
    let mut columns = vec![
        "position".to_string(),
        "row_display_columns".to_string(),
        "id".to_string(),
        "created_at".to_string(),
    ];
    let active_table = target_value_from_query(query)
        .and_then(|target| resolve_target_link(&target, context))
        .map(|link| link.target_table.as_str());
    if let Some(active_table) = active_table {
        columns.extend(
            context
                .columns_by_table
                .get(active_table)
                .into_iter()
                .flatten()
                .map(|column| column.display_name.clone()),
        );
    } else {
        columns.extend(context.available_columns.iter().cloned());
    }
    let mut seen = HashSet::new();
    columns.retain(|column| seen.insert(column.to_ascii_lowercase()));

    columns
        .into_iter()
        .flat_map(|column| {
            ["asc", "desc"].into_iter().map(move |direction| {
                let value = format!("{} {}", column, direction);
                PickerEntry::new(
                    value.clone(),
                    vec![
                        "row ordering".to_string(),
                        format!("column    {}", column),
                        format!("direction {}", direction),
                    ],
                )
                .with_fields(vec![
                    PickerField::new("kind", "order_by_option"),
                    PickerField::new("order_by", &value),
                    PickerField::new("data", &value),
                ])
            })
        })
        .collect()
}

pub fn schedule_active_form_picker_search(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    picker: &mut PickerData,
) {
    let query = picker.input.text().to_string();
    let entries_are_present = !picker.rows.entries().is_empty();
    let Some(form_picker) = picker.form_mode_ref() else {
        return;
    };
    let available_columns = form_picker.available_columns.clone();
    let path = form_picker.path.clone();
    let profile_name = form_picker.profile_name.clone();
    let current_table_name = form_picker.table_name.clone();
    let search_scope = form_picker.search_scope;
    let default_order_by = form_picker.default_order_by.clone();
    let last_dispatched_query = form_picker.last_dispatched_query.clone();
    let loading = form_picker.loading;
    let next_request_id = form_picker.request_id.wrapping_add(1);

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
    let position_query = parse_form_row_command(&query, false);
    let query_has_input =
        !parsed_query.free_query.trim().is_empty() || !parsed_query.must.is_empty();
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

    let path = form_picker.path.clone();
    let profile_name = form_picker.profile_name.clone();
    let table_name = form_picker.table_name.clone();
    let available_columns = form_picker.available_columns.clone();
    let search_scope = form_picker.search_scope;
    let default_order_by = form_picker.default_order_by.clone();
    let query_context = build_form_picker_query_context(app_state, &path, &available_columns);
    let mut parsed_query = parse_form_picker_query(&query, &query_context);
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
        !parsed_query.free_query.trim().is_empty() || !parsed_query.must.is_empty();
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
    let request_id = form_picker.request_id.wrapping_add(1);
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
    apply_default_order(&mut parsed, form_picker.default_order_by.as_deref());
    if parsed.order_error.is_some()
        || parsed.target_column.is_some()
        || parsed
            .table_filter
            .as_deref()
            .is_some_and(|table| table != form_picker.table_name)
        || parsed.free_query.trim().is_empty() && parsed.must.is_empty()
    {
        return None;
    }

    Some(crate::pages::forms::FormFilter {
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
                    form_state.reset_to_empty();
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
                    form_state.reset_to_empty();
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
        PendingFormTarget::FilteredNewEntry(filter) => {
            if let Some(form_state) = app_state.form_state_for_path(path) {
                crate::services::ui_service::UiService::apply_form_filter(
                    grpc_client,
                    form_state,
                    filter,
                    crate::services::ui_service::FormFilterInitialPosition::NewEntry,
                )
                .await?;
                crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
            }
            let _ = runtime::schedule_full_computed_refresh(grpc_client, app_state, path);
            crate::tr!("status-goto-definition-new", "table" => path.to_string())
        }
    };
    app_state.pending_form_picker_selection = None;
    Ok(Some(message))
}

pub async fn load_selected_record(
    app_state: &mut AppState,
    grpc_client: &mut GrpcClient,
    path: &str,
    record_id: i64,
) -> Result<String> {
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
) {
    app_state.pending_form_picker_selection = Some(PendingFormPickerSelection {
        path,
        target: PendingFormTarget::FilteredNewEntry(filter),
    });
}

fn build_picker_entries(
    current_table_name: &str,
    search_scope: FormPickerSearchScope,
    target_column: Option<&str>,
    target_id_query: bool,
    column_filters: &[String],
    columns_by_table: &HashMap<String, Vec<FormPickerColumnOption>>,
    hits: &[Hit],
    position_order: bool,
    order_value: &str,
    base_offset: u32,
) -> Vec<PickerEntry> {
    hits.iter()
        .enumerate()
        .map(|(index, hit)| {
            let mut entry = build_picker_entry(
                current_table_name,
                search_scope,
                target_column,
                target_id_query,
                column_filters,
                columns_by_table,
                hit,
                position_order,
            );
            entry.fields.push(PickerField::new("order_by", order_value));
            entry.fields.push(PickerField::new(
                "filter_offset",
                u64::from(base_offset)
                    .saturating_add(u64::try_from(index).unwrap_or(u64::MAX))
                    .to_string(),
            ));
            entry
        })
        .collect()
}

fn build_picker_entry(
    current_table_name: &str,
    search_scope: FormPickerSearchScope,
    target_column: Option<&str>,
    _target_id_query: bool,
    column_filters: &[String],
    columns_by_table: &HashMap<String, Vec<FormPickerColumnOption>>,
    hit: &Hit,
    position_order: bool,
) -> PickerEntry {
    let content = parse_hit_content(hit);
    let content = remap_hit_content_for_display(content, hit, columns_by_table);
    let display = display_name_for_hit(hit);
    let label = if position_order && target_column.is_none() {
        hit.position
            .map(|position| display_name_for_hit_with_identifier(hit, position))
            .unwrap_or_else(|| display.clone())
    } else if target_column.is_some() {
        display.clone()
    } else {
        match search_scope {
            FormPickerSearchScope::CurrentTable => display.clone(),
            FormPickerSearchScope::ProfileWide if hit.table_name == current_table_name => {
                display.clone()
            }
            FormPickerSearchScope::ProfileWide => format!("{}: {}", hit.table_name, display),
        }
    };
    let aggregate = content
        .iter()
        .filter(|(key, _)| !PICKER_IGNORED_KEYS.contains(&key.as_str()))
        .map(|(_, value)| value.clone())
        .collect::<Vec<_>>()
        .join(" ");

    let mut preview_lines = vec![
        format!("table {}", hit.table_name),
        format!("id    {}", hit.id),
    ];

    if let Some(position) = hit.position {
        preview_lines.push(format!("position {}", position));
    }

    if hit.score > 0.0 {
        preview_lines.push(format!("score {:.3}", hit.score));
    }

    preview_lines.push(String::new());
    preview_lines.push("data".to_string());
    if content.is_empty() {
        preview_lines.push("  (empty)".to_string());
    } else {
        let mut ordered = content.iter().collect::<Vec<_>>();
        ordered.sort_by(|left, right| left.0.cmp(&right.0));
        preview_lines.extend(
            ordered
                .into_iter()
                .map(|(key, value)| format!("  {} : {}", key, value)),
        );
    }

    let mut fields = vec![
        PickerField::new("record_id", hit.id.to_string()),
        PickerField::new("table", &hit.table_name),
        PickerField::new("data", aggregate),
        PickerField::new("completion", row_option_completion_text(&label)),
        PickerField::new(
            "row_display_values",
            serde_json::to_string(&hit.row_display_values).unwrap_or_default(),
        ),
    ];
    if let Some(target_column) = target_column {
        fields.push(PickerField::new("target", target_column));
    }
    fields.extend(
        column_filters
            .iter()
            .map(|column| PickerField::new("column", column)),
    );
    fields.extend(
        content
            .into_iter()
            .map(|(key, value)| PickerField::new(key, value)),
    );

    PickerEntry::new(label, preview_lines).with_fields(fields)
}

fn build_target_picker_entries(context: &FormPickerQueryContext) -> Vec<PickerEntry> {
    context
        .target_links
        .iter()
        .map(|link| {
            PickerEntry::new(
                format!("{} -> {}", link.column_name, link.target_table),
                vec![
                    "reference target".to_string(),
                    format!("column {}", link.column_name),
                    format!("table  {}", link.target_table),
                ],
            )
            .with_fields(vec![
                PickerField::new("kind", "target_option"),
                PickerField::new("target", &link.column_name),
                PickerField::new("table", &link.target_table),
                PickerField::new(
                    "data",
                    format!("{} {}", link.column_name, link.target_table),
                ),
            ])
        })
        .collect()
}

fn build_target_column_picker_entries(
    target_column: Option<&str>,
    columns: &[String],
) -> Vec<PickerEntry> {
    let Some(target_column) = target_column else {
        return Vec::new();
    };

    columns
        .iter()
        .map(|column| {
            PickerEntry::new(
                column.clone(),
                vec![
                    "target table column".to_string(),
                    format!("target {}", target_column),
                    format!("column {}", column),
                ],
            )
            .with_fields(vec![
                PickerField::new("kind", "target_column_option"),
                PickerField::new("target", target_column),
                PickerField::new("column", column),
                PickerField::new("data", column),
            ])
        })
        .collect()
}

async fn perform_form_picker_search(
    grpc_client: &mut GrpcClient,
    profile_name: String,
    table_filter: Option<String>,
    parsed_query: ParsedFormPickerQuery,
    limit: u32,
    offset: Option<u32>,
    order: SearchOrder,
) -> Result<Vec<Hit>> {
    let response = grpc_client
        .search(
            profile_name,
            table_filter,
            parsed_query.free_query,
            parsed_query.must,
            Some(limit),
            offset,
            Some(order),
        )
        .await
        .context("Form picker search failed")?;

    Ok(response.hits)
}

async fn perform_form_picker_position_lookup(
    grpc_client: &mut GrpcClient,
    profile_name: String,
    table_name: String,
    position: i64,
) -> Result<Vec<Hit>> {
    let position = i32::try_from(position).context("Picker row position is too large")?;
    let response = grpc_client
        .get_table_data_by_position(profile_name, table_name.clone(), position)
        .await
        .context("Failed to load picker row by position")?;
    let id = response
        .data
        .get("id")
        .and_then(|value| value.parse::<i64>().ok())
        .context("Picker row did not include a valid id")?;
    let content_json =
        serde_json::to_string(&response.data).context("Failed to serialize picker row data")?;

    Ok(vec![Hit {
        id,
        score: 1.0,
        content_json,
        table_name,
        row_display_values: response.row_display_values,
        row_display_columns: response.row_display_columns,
        position: Some(position as u64),
        ..Default::default()
    }])
}

fn parse_form_picker_query(query: &str, context: &FormPickerQueryContext) -> ParsedFormPickerQuery {
    let valid_columns = context
        .available_columns
        .iter()
        .map(|column| column.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let parsed = parse_form_picker_command_query(query);
    let mut default_tokens: Vec<String> = Vec::new();
    let mut constraints = Vec::new();
    let mut column_filters = Vec::new();
    let mut table_filter = None;
    let mut target_column = None;
    let mut order = FormPickerOrder::default();
    let mut order_error = None;
    let mut saw_order_by = false;
    let mut allow_numeric_id_lookup = true;
    let mut clause_index = 0usize;

    while clause_index < parsed.clauses().len() {
        let clause = &parsed.clauses()[clause_index];
        if clause.is_command(&["order_by"]) {
            if saw_order_by {
                order_error = Some("%order_by may only be specified once".to_string());
                clause_index += 1;
                continue;
            }
            saw_order_by = true;
            let terms = clause.terms();
            if terms.len() != 2 {
                order_error = Some(
                    "%order_by requires exactly a column and direction (asc or desc)".to_string(),
                );
                clause_index += 1;
                continue;
            }
            let direction = match terms[1].to_ascii_lowercase().as_str() {
                "asc" => Some(SearchOrderDirection::Asc),
                "desc" => Some(SearchOrderDirection::Desc),
                _ => None,
            };
            if let Some(direction) = direction {
                order = FormPickerOrder {
                    column: terms[0].to_string(),
                    direction,
                };
            } else {
                order_error = Some(format!(
                    "invalid %order_by direction '{}'; expected asc or desc",
                    terms[1]
                ));
            }
            clause_index += 1;
            continue;
        }
        if clause.is_command(&["target"]) {
            let target = clause.argument_or_empty().to_string();
            if let Some(link) = resolve_target_link(&target, context) {
                table_filter = Some(link.target_table.clone());
                target_column = Some(link.column_name.clone());
            } else {
                default_tokens.push(target);
            }
            default_tokens.extend(clause.selection_query().iter().cloned());
            clause_index += 1;
            continue;
        }

        if clause.is_command(&["table"]) {
            let table_name = clause.argument_or_empty().trim().to_string();
            if !table_name.is_empty() {
                table_filter = Some(table_name);
            }
            default_tokens.extend(clause.selection_query().iter().cloned());
            clause_index += 1;
            continue;
        }

        if let Some(dynamic_column) = clause.command() {
            if !dynamic_column.is_empty()
                && !matches!(
                    dynamic_column,
                    "column" | "col" | "data" | "table" | "target"
                )
            {
                let terms = clause.terms();
                let value = terms.first().copied().unwrap_or("").trim().to_string();
                if !value.is_empty() {
                    let Some(column_option) = resolve_column_for_active_table(
                        dynamic_column,
                        table_filter.as_deref(),
                        context,
                    ) else {
                        default_tokens.push(format!("%{}", dynamic_column));
                        default_tokens.extend(clause.terms().into_iter().map(str::to_string));
                        clause_index += 1;
                        continue;
                    };

                    constraints.push(ColumnConstraint {
                        column: column_option.search_name.clone(),
                        query: value,
                        mode: MatchMode::Fuzzy as i32,
                    });
                    column_filters.push(column_option.display_name.clone());
                    default_tokens.extend(terms.into_iter().skip(1).map(str::to_string));
                } else {
                    default_tokens.push(format!("%{}", dynamic_column));
                    default_tokens.extend(terms.into_iter().map(str::to_string));
                }
                clause_index += 1;
                continue;
            }
        }

        if clause.is_command(&["column", "col"]) {
            if table_filter.is_some() {
                let Some(column) = clause.argument() else {
                    clause_index += 1;
                    continue;
                };

                let value = clause.selection_query_text().trim().to_string();
                let Some(column_option) =
                    resolve_column_for_active_table(column, table_filter.as_deref(), context)
                else {
                    default_tokens.extend(clause.selection_query().iter().cloned());
                    clause_index += 1;
                    continue;
                };
                column_filters.push(column_option.display_name.clone());

                if !value.is_empty() {
                    constraints.push(ColumnConstraint {
                        column: column_option.search_name.clone(),
                        query: value,
                        mode: MatchMode::Fuzzy as i32,
                    });
                } else {
                    default_tokens.extend(clause.selection_query().iter().cloned());
                }

                clause_index += 1;
                continue;
            }

            let column = clause.argument_or_empty().trim().to_string();
            if column.is_empty() {
                clause_index += 1;
                continue;
            }

            let normalized_column = column.to_ascii_lowercase();
            let next_data_clause = parsed
                .clauses()
                .get(clause_index + 1)
                .filter(|clause| clause.is_command(&["data"]));
            let value = if let Some(data_clause) = next_data_clause {
                data_clause.terms().join(" ").trim().to_string()
            } else {
                clause.selection_query_text().trim().to_string()
            };

            if !value.is_empty()
                && valid_columns
                    .iter()
                    .any(|candidate| candidate == &normalized_column)
            {
                constraints.push(ColumnConstraint {
                    column: column.clone(),
                    query: value,
                    mode: MatchMode::Fuzzy as i32,
                });
                column_filters.push(column.clone());
            }

            if next_data_clause.is_some() {
                clause_index += 2;
            } else {
                clause_index += 1;
            }

            continue;
        }

        if clause.is_command(&["data"]) {
            let terms = clause.terms();
            if !terms.is_empty() {
                allow_numeric_id_lookup = false;
            }
            default_tokens.extend(terms.into_iter().map(str::to_string));
            clause_index += 1;
            continue;
        }

        default_tokens.extend(clause.terms().into_iter().map(str::to_string));
        clause_index += 1;
    }

    let free_query = default_tokens.join(" ");
    let row_id_query =
        row_id_query_from_picker_text(&free_query, table_filter.is_some(), allow_numeric_id_lookup);
    if let Some(row_id_query) = row_id_query {
        constraints.push(ColumnConstraint {
            column: "id".to_string(),
            query: row_id_query.to_string(),
            mode: MatchMode::Exact as i32,
        });
        return ParsedFormPickerQuery {
            free_query: String::new(),
            must: constraints,
            table_filter,
            target_column,
            target_id_query: true,
            column_filters,
            order,
            order_error,
            order_explicit: saw_order_by,
        };
    }

    ParsedFormPickerQuery {
        free_query,
        must: constraints,
        table_filter,
        target_column,
        target_id_query: false,
        column_filters,
        order,
        order_error,
        order_explicit: saw_order_by,
    }
}

fn apply_default_order(parsed: &mut ParsedFormPickerQuery, default_order_by: Option<&str>) {
    if parsed.order_explicit {
        return;
    }

    let Some(default_order_by) = default_order_by else {
        return;
    };
    let terms = default_order_by.split_whitespace().collect::<Vec<_>>();
    let [column, direction] = terms.as_slice() else {
        return;
    };
    let direction = match direction.to_ascii_lowercase().as_str() {
        "asc" => SearchOrderDirection::Asc,
        "desc" => SearchOrderDirection::Desc,
        _ => return,
    };
    parsed.order = FormPickerOrder {
        column: (*column).to_string(),
        direction,
    };
}

fn row_id_query_from_picker_text(
    free_query: &str,
    table_is_scoped: bool,
    allow_numeric_id_lookup: bool,
) -> Option<&str> {
    if !allow_numeric_id_lookup {
        return None;
    }

    free_query
        .strip_prefix(':')
        .filter(|value| !value.is_empty() && value.parse::<i64>().is_ok())
        .or_else(|| {
            table_is_scoped
                .then_some(free_query)
                .filter(|value| value.parse::<i64>().is_ok())
        })
}

pub fn parse_form_row_command(command: &str, allow_bare_number: bool) -> Option<i64> {
    let command = command.trim();
    let row_id = if let Some(row_id) = command.strip_prefix(':') {
        row_id
    } else if allow_bare_number {
        command
    } else {
        return None;
    };
    (!row_id.is_empty() && row_id.chars().all(|ch| ch.is_ascii_digit()))
        .then(|| row_id.parse::<i64>().ok())
        .flatten()
}

fn query_matches_existing_row_option_prefix(query: &str, picker: &PickerData) -> bool {
    if parse_form_picker_command_query(query).has_command(&["data", "order_by"]) {
        return false;
    }
    if parse_form_row_command(query, false).is_some() {
        return false;
    }

    let Some(entry) = picker.selected_entry() else {
        return false;
    };

    let has_record_id = entry
        .fields
        .iter()
        .any(|field| field.key == "record_id" && field.value.parse::<i64>().is_ok());
    let has_row_target = entry
        .fields
        .iter()
        .any(|field| matches!(field.key.as_str(), "table" | "target"));

    has_record_id && has_row_target && query_suffix_matches_row_option(query, entry)
}

fn query_suffix_matches_row_option(query: &str, entry: &PickerEntry) -> bool {
    let tokens = query.split_whitespace().collect::<Vec<_>>();
    if tokens.is_empty() {
        return false;
    }

    let option_texts = row_option_match_texts(entry);
    (0..tokens.len()).any(|start| {
        if tokens[start].starts_with('%') {
            return false;
        }

        let suffix = tokens[start..].join(" ").to_ascii_lowercase();
        option_texts.iter().any(|option_text| {
            !suffix.is_empty() && option_text.to_ascii_lowercase().starts_with(&suffix)
        })
    })
}

fn row_option_match_texts(entry: &PickerEntry) -> Vec<String> {
    let mut texts = vec![entry.label.clone()];
    texts.extend(
        entry
            .fields
            .iter()
            .filter(|field| field.key == "completion")
            .map(|field| field.value.clone()),
    );
    texts
}

fn row_option_completion_text(label: &str) -> String {
    let char_count = label.chars().count();
    if char_count <= FORM_PICKER_COMPLETION_MAX_CHARS {
        return label.to_string();
    }

    let keep = FORM_PICKER_COMPLETION_MAX_CHARS
        .saturating_sub(FORM_PICKER_COMPLETION_ELLIPSIS.chars().count());
    let mut truncated = label.chars().take(keep).collect::<String>();
    truncated.push_str(FORM_PICKER_COMPLETION_ELLIPSIS);
    truncated
}

fn build_form_picker_query_context(
    app_state: &AppState,
    path: &str,
    available_columns: &[String],
) -> FormPickerQueryContext {
    let Some(form_state) = app_state.form_state_for_path_ref(path) else {
        return FormPickerQueryContext {
            available_columns: available_columns.to_vec(),
            ..Default::default()
        };
    };

    let target_links = form_state
        .fields
        .iter()
        .filter(|field| field.is_link)
        .filter_map(|field| {
            Some(FormPickerTargetLink {
                column_name: field.data_key.clone(),
                display_name: field.display_name.clone(),
                target_table: field.link_target_table.clone()?,
            })
        })
        .collect::<Vec<_>>();

    let mut columns_by_table = HashMap::new();
    for link in &target_links {
        let cache_key = format!("{}.{}", form_state.profile_name, link.target_table);
        if let Some(schema) = app_state.schema_cache.get(&cache_key) {
            columns_by_table.insert(
                link.target_table.clone(),
                column_options_from_schema(schema),
            );
        } else if let Some(column_types) = form_state.table_column_types.get(&link.target_table) {
            let mut columns = column_types.keys().cloned().collect::<Vec<_>>();
            columns.retain(|column| {
                !PICKER_IGNORED_KEYS.contains(&column.as_str())
                    && !column.chars().all(|ch| ch.is_ascii_digit())
            });
            columns.sort();
            columns_by_table.insert(
                link.target_table.clone(),
                columns
                    .into_iter()
                    .map(|column| FormPickerColumnOption {
                        display_name: column.clone(),
                        search_name: column,
                    })
                    .collect(),
            );
        }
    }

    FormPickerQueryContext {
        available_columns: available_columns.to_vec(),
        target_links,
        columns_by_table,
    }
}

fn resolve_target_link<'a>(
    target: &str,
    context: &'a FormPickerQueryContext,
) -> Option<&'a FormPickerTargetLink> {
    let normalized = target.to_ascii_lowercase();
    context.target_links.iter().find(|link| {
        link.column_name.eq_ignore_ascii_case(&normalized)
            || link.display_name.eq_ignore_ascii_case(&normalized)
            || link.target_table.eq_ignore_ascii_case(&normalized)
    })
}

fn target_schema_is_missing(
    app_state: &AppState,
    profile_name: &str,
    query: &str,
    context: &FormPickerQueryContext,
) -> bool {
    let Some(target) = target_value_from_query(query) else {
        return false;
    };
    let Some(link) = resolve_target_link(&target, context) else {
        return false;
    };
    let cache_key = format!("{}.{}", profile_name, link.target_table);
    !app_state.schema_cache.contains_key(&cache_key)
}

fn column_options_from_schema(
    schema: &common::proto::komp_ac::table_structure::TableStructureResponse,
) -> Vec<FormPickerColumnOption> {
    let mut next_user_column_ordinal = 1usize;
    schema
        .columns
        .iter()
        .filter(|column| !PICKER_IGNORED_KEYS.contains(&column.name.as_str()))
        .map(|column| {
            let search_name = if column.name.ends_with("_id") {
                column.name.clone()
            } else {
                let physical_name = next_user_column_ordinal.to_string();
                next_user_column_ordinal += 1;
                physical_name
            };

            FormPickerColumnOption {
                display_name: column.name.clone(),
                search_name,
            }
        })
        .collect()
}

fn resolve_column_for_active_table(
    column: &str,
    table_filter: Option<&str>,
    context: &FormPickerQueryContext,
) -> Option<FormPickerColumnOption> {
    let Some(table_filter) = table_filter else {
        return context
            .available_columns
            .iter()
            .find(|candidate| candidate.eq_ignore_ascii_case(column))
            .map(|candidate| FormPickerColumnOption {
                display_name: candidate.clone(),
                search_name: candidate.clone(),
            });
    };

    context
        .columns_by_table
        .get(table_filter)?
        .iter()
        .find(|candidate| {
            candidate.display_name.eq_ignore_ascii_case(column)
                || candidate.search_name.eq_ignore_ascii_case(column)
        })
        .cloned()
}

fn active_target_column_display_names(
    query: &str,
    context: &FormPickerQueryContext,
) -> Vec<String> {
    let Some(target) = target_value_from_query(query) else {
        return Vec::new();
    };
    let Some(link) = resolve_target_link(&target, context) else {
        return Vec::new();
    };
    context
        .columns_by_table
        .get(&link.target_table)
        .map(|columns| {
            columns
                .iter()
                .map(|column| column.display_name.clone())
                .collect()
        })
        .unwrap_or_default()
}

fn target_value_from_query(query: &str) -> Option<String> {
    parse_form_picker_command_query(query)
        .first_command_value(&["target"])
        .map(str::to_string)
}

fn target_scope_is_active(query: &str) -> bool {
    parse_form_picker_command_query(query).has_command(&["target"])
        || query.trim_end().ends_with("%target")
}

fn target_column_scope_needs_options(query: &str) -> bool {
    let parsed = parse_form_picker_command_query(query);
    let tokens = parsed.tokens();
    let Some(column_index) = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "%column" | "%col"))
    else {
        return false;
    };

    if !parsed.has_command(&["target"]) {
        return false;
    }

    match tokens.get(column_index + 1) {
        None => true,
        Some(token) if token.starts_with('%') => true,
        Some(_) if tokens.get(column_index + 2).is_none() => !parsed.ends_with_whitespace(),
        Some(_) => false,
    }
}

fn target_column_scope_suggestion_only(query: &str) -> bool {
    let trimmed = query.trim_end();
    let parsed = parse_form_picker_command_query(trimmed);
    let tokens = parsed.tokens();
    let Some(target_index) = tokens.iter().position(|token| token == "%target") else {
        return false;
    };

    if tokens
        .iter()
        .any(|token| matches!(token.as_str(), "%column" | "%col"))
    {
        return false;
    }

    let Some(target_value) = tokens.get(target_index + 1) else {
        return false;
    };
    if target_value.starts_with('%') {
        return false;
    }

    tokens.last().is_some_and(|token| token.starts_with('%'))
}

fn parse_form_picker_command_query(query: &str) -> crate::picker::query::PickerCommandQuery {
    parse_picker_command_query_with_specs(
        query,
        &[
            PickerCommandSpec::new("target", PickerCommandArgument::Required),
            PickerCommandSpec::new("table", PickerCommandArgument::Required),
            PickerCommandSpec::new("column", PickerCommandArgument::Required).with_aliases(["col"]),
            PickerCommandSpec::new("data", PickerCommandArgument::None),
            PickerCommandSpec::new("order_by", PickerCommandArgument::None),
        ],
    )
}

fn display_name_for_hit(hit: &Hit) -> String {
    display_name_for_hit_with_identifier(hit, hit.id)
}

fn display_name_for_hit_with_identifier(hit: &Hit, identifier: impl std::fmt::Display) -> String {
    crate::link_display::link_display(&crate::link_display::hit_display_parts(hit), identifier)
}

fn remap_hit_content_for_display(
    content: HashMap<String, String>,
    hit: &Hit,
    columns_by_table: &HashMap<String, Vec<FormPickerColumnOption>>,
) -> HashMap<String, String> {
    let Some(columns) = columns_by_table.get(&hit.table_name) else {
        return content;
    };

    let physical_to_display = columns
        .iter()
        .map(|column| (column.search_name.as_str(), column.display_name.as_str()))
        .collect::<HashMap<_, _>>();

    content
        .into_iter()
        .map(|(key, value)| {
            let display_key = physical_to_display
                .get(key.as_str())
                .copied()
                .unwrap_or(key.as_str())
                .to_string();
            (display_key, value)
        })
        .collect()
}

fn parse_hit_content(hit: &Hit) -> HashMap<String, String> {
    let Ok(json) = serde_json::from_str::<HashMap<String, JsonValue>>(&hit.content_json) else {
        return HashMap::new();
    };

    json.into_iter()
        .map(|(key, value)| (key, json_value_to_string(&value)))
        .collect()
}

fn json_value_to_string(value: &JsonValue) -> String {
    match value {
        JsonValue::Null => String::new(),
        JsonValue::Bool(value) => value.to_string(),
        JsonValue::Number(value) => value.to_string(),
        JsonValue::String(value) => value.clone(),
        JsonValue::Array(values) => values
            .iter()
            .map(json_value_to_string)
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        JsonValue::Object(_) => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tui_pages::canvas::TextInputEventOutcome;

    fn query_context() -> FormPickerQueryContext {
        FormPickerQueryContext {
            available_columns: vec!["invoice_number".to_string(), "customer_id".to_string()],
            target_links: vec![FormPickerTargetLink {
                column_name: "customer_id".to_string(),
                display_name: "customer".to_string(),
                target_table: "customer".to_string(),
            }],
            columns_by_table: HashMap::from([(
                "customer".to_string(),
                vec![
                    FormPickerColumnOption {
                        display_name: "id".to_string(),
                        search_name: "id".to_string(),
                    },
                    FormPickerColumnOption {
                        display_name: "name".to_string(),
                        search_name: "1".to_string(),
                    },
                    FormPickerColumnOption {
                        display_name: "city".to_string(),
                        search_name: "2".to_string(),
                    },
                ],
            )]),
        }
    }

    fn columns_by_table() -> HashMap<String, Vec<FormPickerColumnOption>> {
        query_context().columns_by_table
    }

    #[test]
    fn configured_default_order_keeps_current_table_picker_query_empty() {
        let form_state = FormState::new("finance".to_string(), "invoice".to_string(), Vec::new());
        let picker = build_form_picker(
            "finance/invoice",
            &form_state,
            FormPickerSearchScope::CurrentTable,
            Some("row_display_columns asc"),
        );

        assert!(picker.input_ref().text().is_empty());
        assert_eq!(
            picker.form_mode_ref().unwrap().default_order_by.as_deref(),
            Some("row_display_columns asc")
        );
    }

    #[test]
    fn builtin_position_order_keeps_picker_query_empty() {
        let form_state = FormState::new("finance".to_string(), "invoice".to_string(), Vec::new());
        let picker = build_form_picker(
            "finance/invoice",
            &form_state,
            FormPickerSearchScope::CurrentTable,
            None,
        );

        assert!(picker.input_ref().text().is_empty());
    }

    #[test]
    fn form_picker_defaults_to_position_descending() {
        let parsed = parse_form_picker_query("", &query_context());

        assert_eq!(parsed.order.column, "position");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Desc);
        assert!(parsed.order_error.is_none());
    }

    #[test]
    fn configured_default_order_is_applied_without_becoming_explicit() {
        let mut parsed = parse_form_picker_query("", &query_context());

        apply_default_order(&mut parsed, Some("row_display_columns asc"));

        assert_eq!(parsed.order.column, "row_display_columns");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Asc);
        assert!(!parsed.order_explicit);
    }

    #[test]
    fn explicit_order_overrides_configured_default() {
        let mut parsed = parse_form_picker_query("%order_by created_at desc", &query_context());

        apply_default_order(&mut parsed, Some("row_display_columns asc"));

        assert_eq!(parsed.order.column, "created_at");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Desc);
        assert!(parsed.order_explicit);
    }

    #[test]
    fn order_by_is_parsed_without_leaking_into_search_text() {
        let parsed = parse_form_picker_query(
            "%data acme %order_by row_display_columns asc",
            &query_context(),
        );

        assert_eq!(parsed.free_query, "acme");
        assert_eq!(parsed.order.column, "row_display_columns");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Asc);
        assert!(parsed.order_error.is_none());
    }

    #[test]
    fn order_by_rejects_unknown_direction() {
        let parsed = parse_form_picker_query("%order_by created_at sideways", &query_context());

        assert!(
            parsed
                .order_error
                .is_some_and(|error| error.contains("asc or desc"))
        );
    }

    #[test]
    fn order_by_options_include_columns_and_both_directions() {
        let entries = build_order_by_picker_entries("", &query_context());

        assert!(
            entries
                .iter()
                .any(|entry| entry.label == "invoice_number asc")
        );
        assert!(entries.iter().any(|entry| entry.label == "created_at desc"));
        assert!(
            entries
                .iter()
                .any(|entry| entry.label == "row_display_columns asc")
        );
    }

    #[test]
    fn completing_order_by_preserves_other_query_clauses() {
        assert_eq!(
            complete_order_by_query("%data acme %order_by na %column city", "name asc"),
            "%data acme %order_by name asc %column city "
        );
    }

    #[test]
    fn target_scope_switches_search_to_referenced_table() {
        let parsed = parse_form_picker_query("%target customer_id", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert_eq!(parsed.target_column.as_deref(), Some("customer_id"));
        assert!(parsed.must.is_empty());
        assert!(parsed.free_query.is_empty());
    }

    #[test]
    fn target_column_scope_builds_backend_constraint() {
        let parsed = parse_form_picker_query("%target customer_id %name acme", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "1");
        assert_eq!(parsed.must[0].query, "acme");
        assert_eq!(parsed.must[0].mode, MatchMode::Fuzzy as i32);
    }

    #[test]
    fn target_mode_column_data_scope_uses_target_table_columns() {
        let parsed = parse_form_picker_query(
            "%target customer_id %column city bratislava",
            &query_context(),
        );

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "2");
        assert_eq!(parsed.must[0].query, "bratislava");
        assert_eq!(parsed.must[0].mode, MatchMode::Fuzzy as i32);
        assert_eq!(parsed.column_filters, vec!["city"]);
        assert!(parsed.free_query.is_empty());
    }

    #[test]
    fn target_mode_data_scope_searches_target_table_free_text() {
        let parsed = parse_form_picker_query("%target customer_id %data acme", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "acme");
    }

    #[test]
    fn target_mode_numeric_data_scope_searches_all_target_table_text() {
        let parsed = parse_form_picker_query("%target customer_id %data 42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "42");
        assert!(!parsed.target_id_query);
    }

    #[test]
    fn table_mode_numeric_data_scope_searches_all_table_text() {
        let parsed = parse_form_picker_query("%table customer %data 42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "42");
        assert!(!parsed.target_id_query);
    }

    #[test]
    fn colon_number_searches_row_id_without_explicit_scope() {
        let parsed = parse_form_picker_query(":42", &query_context());

        assert!(parsed.free_query.is_empty());
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "id");
        assert_eq!(parsed.must[0].query, "42");
        assert_eq!(parsed.must[0].mode, MatchMode::Exact as i32);
        assert!(parsed.target_id_query);
    }

    #[test]
    fn colon_number_in_table_mode_searches_row_id() {
        let parsed = parse_form_picker_query("%table customer :42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.free_query.is_empty());
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "id");
        assert_eq!(parsed.must[0].query, "42");
        assert_eq!(parsed.must[0].mode, MatchMode::Exact as i32);
        assert!(parsed.target_id_query);
    }

    #[test]
    fn data_scope_keeps_colon_number_as_freeform_search_text() {
        let parsed = parse_form_picker_query("%data :42", &query_context());

        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, ":42");
        assert!(!parsed.target_id_query);
    }

    #[test]
    fn data_scope_keeps_freeform_search_text() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("data", "Acme Bratislava 123 Main Street"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("%data ".to_string());
        picker.refresh_filter();

        assert_eq!(picker.input_ref().suggestion_suffix(), None);

        picker.input_mut().set_text("%data Ac".to_string());
        picker.refresh_filter();

        assert_eq!(picker.input_ref().suggestion_suffix(), None);
        assert_eq!(picker.filtered_len(), 1);
        assert!(!query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));

        assert_eq!(
            picker.autocomplete_selected(),
            TextInputEventOutcome::Ignored
        );
        assert_eq!(picker.input_ref().text(), "%data Ac");
    }

    #[test]
    fn target_mode_plain_text_searches_target_table_free_text() {
        let parsed = parse_form_picker_query("%target customer_id acme", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "acme");
    }

    #[test]
    fn target_column_scope_requests_options_before_search_value() {
        assert!(target_column_scope_needs_options(
            "%target customer_id %column"
        ));
        assert!(target_column_scope_needs_options(
            "%target customer_id %column name"
        ));
        assert!(!target_column_scope_needs_options(
            "%target customer_id %column name "
        ));
        assert!(!target_column_scope_needs_options(
            "%target customer_id %column name acme"
        ));
    }

    #[test]
    fn target_column_scope_after_column_space_is_row_search() {
        let parsed = parse_form_picker_query("%target customer_id %column city ", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.column_filters, vec!["city"]);
        assert!(!target_column_scope_needs_options(
            "%target customer_id %column city "
        ));
    }

    #[test]
    fn bare_number_in_target_mode_searches_target_id() {
        let parsed = parse_form_picker_query("%target customer_id 42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.free_query.is_empty());
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "id");
        assert_eq!(parsed.must[0].query, "42");
        assert_eq!(parsed.must[0].mode, MatchMode::Exact as i32);
    }

    #[test]
    fn picker_entries_include_target_and_content_fields_for_scoped_filtering() {
        let hit = Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"name":"Acme","city":"Bratislava"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::ProfileWide,
            Some("customer_id"),
            false,
            &["city".to_string()],
            &columns_by_table(),
            &hit,
            false,
        );

        assert!(
            entry
                .fields
                .iter()
                .any(|field| field.key == "target" && field.value == "customer_id")
        );
        assert!(
            entry
                .fields
                .iter()
                .any(|field| field.key == "column" && field.value == "city")
        );
        assert!(
            entry
                .fields
                .iter()
                .any(|field| field.key == "name" && field.value == "Acme")
        );
    }

    #[test]
    fn picker_entries_include_bounded_completion_field() {
        let hit = Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"name":"abcdefghijklmnopqrstuvwxyz1234567890"}"#.to_string(),
            table_name: "invoice".to_string(),
            row_display_values: vec!["abcdefghijklmnopqrstuvwxyz1234567890".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::CurrentTable,
            None,
            false,
            &[],
            &HashMap::new(),
            &hit,
            false,
        );
        let completion = entry
            .fields
            .iter()
            .find(|field| field.key == "completion")
            .map(|field| field.value.as_str());

        assert_eq!(completion, Some("abcdefghijklmnopqrstuvwxyz1..."));
    }

    #[test]
    fn position_order_keeps_display_value_and_uses_position_suffix() {
        let hit = Hit {
            id: 8123,
            score: 0.0,
            content_json: r#"{"id":8123,"name":"Acme"}"#.to_string(),
            table_name: "invoice".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: Some(5000),
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::CurrentTable,
            None,
            false,
            &[],
            &HashMap::new(),
            &hit,
            true,
        );

        assert_eq!(entry.label, "Acme:5000");
        assert!(
            entry
                .preview_lines
                .iter()
                .any(|line| line == "position 5000")
        );
    }

    #[test]
    fn completed_order_scope_keeps_returned_rows_visible() {
        let hit = Hit {
            id: 42,
            score: 0.0,
            content_json: r#"{"id":42,"name":"Acme"}"#.to_string(),
            table_name: "invoice".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: Some(1),
            ..Default::default()
        };
        let entries = build_picker_entries(
            "invoice",
            FormPickerSearchScope::CurrentTable,
            None,
            false,
            &[],
            &HashMap::new(),
            &[hit],
            false,
            "name asc",
            0,
        );
        let mut picker = PickerData::with_entries(entries);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker
            .input_mut()
            .set_text("%order_by name asc".to_string());
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
    }

    #[test]
    fn picker_entries_display_aliases_for_physical_content_keys() {
        let hit = Hit {
            id: 42,
            score: 1.0,
            content_json: r#"{"id":42,"1":"Acme","2":"Bratislava"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::ProfileWide,
            Some("customer_id"),
            false,
            &["city".to_string()],
            &columns_by_table(),
            &hit,
            false,
        );

        assert!(
            entry
                .fields
                .iter()
                .any(|field| field.key == "name" && field.value == "Acme")
        );
        assert!(
            entry
                .preview_lines
                .iter()
                .any(|line| line == "  city : Bratislava")
        );
        assert!(!entry.fields.iter().any(|field| field.key == "1"));
    }

    #[test]
    fn target_id_results_keep_all_display_values_on_one_line() {
        let hit = Hit {
            id: 1,
            score: 1.0,
            content_json: r#"{"id":1,"short_name":"aa","long_name":"Long name"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["aa".to_string(), "Long name".to_string()],
            row_display_columns: vec!["short_name".to_string(), "long_name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::ProfileWide,
            Some("customer_id"),
            true,
            &[],
            &columns_by_table(),
            &hit,
            false,
        );

        assert_eq!(entry.label, "aa Long name:1");
    }

    #[test]
    fn target_mode_text_results_use_the_configured_display_label() {
        let hit = Hit {
            id: 3,
            score: 1.0,
            content_json: r#"{"id":3,"name":"a"}"#.to_string(),
            table_name: "table_1".to_string(),
            row_display_values: vec!["a".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "table_2",
            FormPickerSearchScope::CurrentTable,
            Some("table_1_id"),
            false,
            &[],
            &HashMap::new(),
            &hit,
            false,
        );

        assert_eq!(entry.label, "a:3");
    }

    #[test]
    fn target_picker_entries_are_selectable_reference_options() {
        let entries = build_target_picker_entries(&query_context());
        let picker = PickerData::with_entries(entries);

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("customer_id -> customer")
        );
        assert_eq!(
            selected_target_option(&picker).as_deref(),
            Some("customer_id")
        );
    }

    #[test]
    fn target_column_picker_entries_are_selectable_column_options() {
        let entries = build_target_column_picker_entries(
            Some("customer_id"),
            &["id".to_string(), "name".to_string()],
        );
        let picker = PickerData::with_entries(entries);

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("id")
        );
        assert_eq!(
            selected_target_column_option(&picker),
            Some(("customer_id".to_string(), "id".to_string()))
        );
    }

    #[test]
    fn target_row_selection_requires_target_query() {
        let hit = Hit {
            id: 3,
            score: 1.0,
            content_json: r#"{"id":3,"1":"Acme"}"#.to_string(),
            table_name: "customer".to_string(),
            row_display_values: vec!["Acme".to_string()],
            row_display_columns: vec!["name".to_string()],
            position: None,
            ..Default::default()
        };

        let entry = build_picker_entry(
            "invoice",
            FormPickerSearchScope::CurrentTable,
            Some("customer_id"),
            false,
            &[],
            &columns_by_table(),
            &hit,
            false,
        );
        let mut picker = PickerData::with_entries(vec![entry]);

        assert_eq!(selected_target_row(&picker), None);

        picker
            .input_mut()
            .set_text("%target customer_id acme".to_string());

        assert_eq!(
            selected_target_row(&picker),
            Some((
                "customer_id".to_string(),
                3,
                "Acme:3".to_string(),
                vec!["Acme".to_string()],
            ))
        );
    }

    #[test]
    fn exact_target_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker
            .input_mut()
            .set_text("%target customer_id customer:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn exact_target_column_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
            PickerField::new("column", "city"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker
            .input_mut()
            .set_text("%target customer_id %column city customer:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn dynamic_scope_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
            PickerField::new("name", "acme"),
            PickerField::new("city", "bratislava"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(
            FormPickerSearchScope::CurrentTable,
            &["city".to_string()],
        ));
        picker
            .input_mut()
            .set_text("%target customer_id %city bratislava customer:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn multiple_dynamic_scopes_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
            PickerField::new("name", "acme"),
            PickerField::new("city", "bratislava"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(
            FormPickerSearchScope::CurrentTable,
            &["name".to_string(), "city".to_string()],
        ));
        picker
            .input_mut()
            .set_text("%target customer_id %name acme %city bratislava customer:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn partial_row_option_query_keeps_existing_selection_options() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("%target customer_id customer");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn exact_raw_row_option_query_keeps_existing_selection() {
        let entry = PickerEntry::new("apple:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "invoice"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("apple:3");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn colon_row_id_query_does_not_keep_existing_selection_option() {
        let entry = PickerEntry::new(":3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "invoice"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text(":3");
        picker.refresh_filter();

        assert!(!query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn partial_raw_row_option_query_keeps_existing_selection_options() {
        let entry = PickerEntry::new("apple:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "invoice"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("app");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn non_prefix_row_option_query_still_allows_search() {
        let entry = PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("table", "customer"),
            PickerField::new("target", "customer_id"),
        ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker.input_mut().set_text("%target customer_id acme");
        picker.refresh_filter();

        assert!(!query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }

    #[test]
    fn long_row_option_query_matches_bounded_completion_text() {
        let entry =
            PickerEntry::new("abcdefghijklmnopqrstuvwxyz1234567890:3", vec![]).with_fields(vec![
                PickerField::new("record_id", "3"),
                PickerField::new("table", "invoice"),
                PickerField::new("completion", "abcdefghijklmnopqrstuvwxyz1..."),
            ]);
        let mut picker = PickerData::with_entries(vec![entry]);
        picker.set_scopes(form_picker_scopes(FormPickerSearchScope::CurrentTable, &[]));
        picker
            .input_mut()
            .set_text("abcdefghijklmnopqrstuvwxyz1...");
        picker.refresh_filter();

        assert!(query_matches_existing_row_option_prefix(
            &picker.input_ref().text(),
            &picker
        ));
    }
}
