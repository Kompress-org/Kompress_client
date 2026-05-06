use crate::pages::forms::runtime;
use crate::pages::forms::FormState;
use crate::picker::{
    FormPickerSearchScope, FormPickerState, PickerData, PickerEntry, PickerField, PickerScope,
};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::{AppState, PendingFormPickerSelection};
use anyhow::{Context, Result};
use common::proto::komp_ac::search::{search_response::Hit, ColumnConstraint, MatchMode};
use serde_json::Value as JsonValue;
use std::collections::HashMap;

const FORM_PICKER_RESULT_LIMIT: u32 = 25;
const PICKER_IGNORED_KEYS: &[&str] = &["id", "deleted", "created_at"];

#[derive(Debug, Clone)]
pub struct AsyncFormPickerResult {
    pub path: String,
    pub request_id: u64,
    pub result: Result<Vec<Hit>, String>,
}

#[derive(Debug, Clone)]
struct ParsedFormPickerQuery {
    free_query: String,
    must: Vec<ColumnConstraint>,
    table_filter: Option<String>,
}

pub fn build_form_picker(
    path: &str,
    form_state: &FormState,
    search_scope: FormPickerSearchScope,
) -> PickerData {
    let available_columns = form_state
        .fields
        .iter()
        .map(|field| field.data_key.clone())
        .collect::<Vec<_>>();

    let mut picker = PickerData::with_entries(Vec::new());
    picker.title = Some(match search_scope {
        FormPickerSearchScope::CurrentTable => format!("{} rows", form_state.table_name),
        FormPickerSearchScope::ProfileWide => format!("{} profile rows", form_state.profile_name),
    });
    picker.query_placeholder = match search_scope {
        FormPickerSearchScope::CurrentTable => {
            "search current table or use %column <name> %data <value>".to_string()
        }
        FormPickerSearchScope::ProfileWide => {
            "search profile rows or use %table, %column <name> %data <value>".to_string()
        }
    };
    picker.empty_preview = match search_scope {
        FormPickerSearchScope::CurrentTable => "Loading latest rows...".to_string(),
        FormPickerSearchScope::ProfileWide => "Type to search this profile.".to_string(),
    };
    let mut scopes = vec![
        PickerScope::new("column", "Column", vec!["column".to_string()])
            .with_aliases(["col"])
            .with_completion_key("column"),
        PickerScope::new("data", "Data", vec!["data".to_string()]).with_completion_key("data"),
    ];
    if matches!(search_scope, FormPickerSearchScope::ProfileWide) {
        scopes.push(
            PickerScope::new("table", "Table", vec!["table".to_string()])
                .with_completion_key("table"),
        );
    }
    picker.set_scopes(scopes);
    picker.set_form_mode(FormPickerState::new(
        path.to_string(),
        form_state.profile_name.clone(),
        form_state.table_name.clone(),
        search_scope,
        available_columns,
    ));
    picker
}

pub fn schedule_active_form_picker_search(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    picker: &mut PickerData,
) {
    let query = picker.input.text().to_string();
    let entries_are_present = !picker.source_entries.is_empty();
    let Some(form_picker) = picker.form_mode_ref() else {
        return;
    };
    let available_columns = form_picker.available_columns.clone();
    let path = form_picker.path.clone();
    let profile_name = form_picker.profile_name.clone();
    let current_table_name = form_picker.table_name.clone();
    let search_scope = form_picker.search_scope;
    let last_dispatched_query = form_picker.last_dispatched_query.clone();
    let loading = form_picker.loading;
    let next_request_id = form_picker.request_id.wrapping_add(1);

    if loading && last_dispatched_query == query {
        return;
    }

    if !loading && last_dispatched_query == query && entries_are_present {
        return;
    }

    let parsed_query = parse_form_picker_query(&query, &available_columns);
    let effective_table_filter = match search_scope {
        FormPickerSearchScope::CurrentTable => Some(current_table_name.clone()),
        FormPickerSearchScope::ProfileWide => parsed_query.table_filter.clone(),
    };
    let should_query = !parsed_query.free_query.trim().is_empty()
        || !parsed_query.must.is_empty()
        || effective_table_filter.is_some();

    if !should_query {
        if let Some(form_picker) = picker.form_mode_mut() {
            form_picker.last_dispatched_query = query;
            form_picker.loading = false;
        }
        picker.set_entries(Vec::new());
        picker.empty_preview = "Type to search this profile.".to_string();
        return;
    }

    if let Some(form_picker) = picker.form_mode_mut() {
        form_picker.request_id = next_request_id;
        form_picker.last_dispatched_query = query.clone();
        form_picker.loading = true;
    }
    let request_id = next_request_id;
    picker.set_entries(Vec::new());
    picker.empty_preview = "Loading rows...".to_string();

    let sender = app_state.forms_runtime.picker_result_sender.clone();
    let mut grpc_client = grpc_client.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let result = perform_form_picker_search(
            &mut grpc_client,
            profile_name,
            effective_table_filter,
            parsed_query,
        )
        .await
        .map_err(|error| error.to_string());
        let _ = sender.send(AsyncFormPickerResult {
            path,
            request_id,
            result,
        });
    });
}

pub fn apply_pending_picker_results(
    app_state: &mut AppState,
    router: &crate::navigation::Router,
    orchestrator: &mut crate::action_engine::orchestrator::logic::InputOrchestrator,
) -> bool {
    let mut needs_redraw = false;

    while let Ok(result) = app_state.forms_runtime.picker_result_receiver.try_recv() {
        app_state.forms_runtime.finish_job();
        let Some(picker) = orchestrator.focus_manager.get_picker_data_mut() else {
            continue;
        };
        let Some(form_picker) = picker.form_mode_mut() else {
            continue;
        };
        if form_picker.path != result.path || form_picker.request_id != result.request_id {
            continue;
        }

        form_picker.loading = false;
        let search_scope = form_picker.search_scope;
        match result.result {
            Ok(hits) => {
                let current_table_name = app_state
                    .form_state_for_path_ref(&result.path)
                    .map(|form_state| form_state.table_name.clone());
                let entries = current_table_name
                    .as_deref()
                    .map(|table_name| build_picker_entries(table_name, search_scope, &hits))
                    .unwrap_or_default();
                picker.set_entries(entries);
                picker.empty_preview = if hits.is_empty() {
                    "No rows matched this query.".to_string()
                } else {
                    "Select a row to load it into the form.".to_string()
                };
            }
            Err(error) => {
                picker.set_entries(Vec::new());
                picker.empty_preview = format!("Search failed: {}", error);
                app_state.interaction.command_message = format!("Picker search failed: {}", error);
            }
        }

        if !matches!(router.current, crate::navigation::Page::Form(_)) {
            orchestrator.apply_focus_intent(crate::focus_manager::FocusIntent::ClearOverlay);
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

    let message = load_selected_record(app_state, grpc_client, path, selection.record_id).await?;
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

    let response = grpc_client
        .get_table_data(profile_name.clone(), table_name.clone(), record_id)
        .await
        .with_context(|| {
            format!(
                "Failed to load search result {} for table {}.{}",
                record_id, profile_name, table_name
            )
        })?;

    if let Some(form_state) = app_state.form_state_for_path(path) {
        form_state.update_from_response(&response.data, form_state.current_position);
    }

    let _ = runtime::schedule_full_computed_refresh(grpc_client, app_state, path);

    Ok(format!(
        "Loaded search result ID {} for {}.{}",
        record_id, profile_name, table_name
    ))
}

pub fn set_pending_selection(app_state: &mut AppState, path: String, record_id: i64) {
    app_state.pending_form_picker_selection = Some(PendingFormPickerSelection { path, record_id });
}

fn build_picker_entries(
    current_table_name: &str,
    search_scope: FormPickerSearchScope,
    hits: &[Hit],
) -> Vec<PickerEntry> {
    hits.iter()
        .map(|hit| build_picker_entry(current_table_name, search_scope, hit))
        .collect()
}

fn build_picker_entry(
    current_table_name: &str,
    search_scope: FormPickerSearchScope,
    hit: &Hit,
) -> PickerEntry {
    let content = parse_hit_content(hit);
    let display = display_name_for_hit(hit);
    let label = match search_scope {
        FormPickerSearchScope::CurrentTable => display.clone(),
        FormPickerSearchScope::ProfileWide if hit.table_name == current_table_name => {
            display.clone()
        }
        FormPickerSearchScope::ProfileWide => format!("{}: {}", hit.table_name, display),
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

    if hit.score > 0.0 {
        preview_lines.push(format!("score {:.3}", hit.score));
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
        PickerField::new("record_id", hit.id.to_string()),
        PickerField::new("table", &hit.table_name),
        PickerField::new("data", aggregate),
    ])
}

async fn perform_form_picker_search(
    grpc_client: &mut GrpcClient,
    profile_name: String,
    table_filter: Option<String>,
    parsed_query: ParsedFormPickerQuery,
) -> Result<Vec<Hit>> {
    let response = grpc_client
        .search(
            profile_name,
            table_filter,
            parsed_query.free_query,
            parsed_query.must,
            Some(FORM_PICKER_RESULT_LIMIT),
        )
        .await
        .context("Tantivy picker search failed")?;

    Ok(response.hits)
}

fn parse_form_picker_query(query: &str, available_columns: &[String]) -> ParsedFormPickerQuery {
    let valid_columns = available_columns
        .iter()
        .map(|column| column.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let tokens = query.split_whitespace().collect::<Vec<_>>();
    let mut default_tokens = Vec::new();
    let mut constraints = Vec::new();
    let mut table_filter = None;
    let mut index = 0usize;

    while index < tokens.len() {
        let token = tokens[index];
        if token == "%table" {
            index += 1;
            let mut table_tokens = Vec::new();
            while index < tokens.len() && !tokens[index].starts_with('%') {
                table_tokens.push(tokens[index]);
                index += 1;
            }
            let table_name = table_tokens.join(" ").trim().to_string();
            if !table_name.is_empty() {
                table_filter = Some(table_name);
            }
            continue;
        }

        if matches!(token, "%column" | "%col") {
            let mut column_tokens = Vec::new();
            index += 1;
            while index < tokens.len() && !tokens[index].starts_with('%') {
                column_tokens.push(tokens[index]);
                index += 1;
            }

            let column = column_tokens.join(" ").trim().to_string();
            if column.is_empty() {
                continue;
            }

            let normalized_column = column.to_ascii_lowercase();
            if index < tokens.len() && tokens[index] == "%data" {
                index += 1;
                let mut value_tokens = Vec::new();
                while index < tokens.len() && !tokens[index].starts_with('%') {
                    value_tokens.push(tokens[index]);
                    index += 1;
                }

                let value = value_tokens.join(" ").trim().to_string();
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
                }
            } else {
                default_tokens.extend(column_tokens);
            }

            continue;
        }

        if token == "%data" {
            index += 1;
            while index < tokens.len() && !tokens[index].starts_with('%') {
                default_tokens.push(tokens[index]);
                index += 1;
            }
            continue;
        }

        default_tokens.push(token);
        index += 1;
    }

    ParsedFormPickerQuery {
        free_query: default_tokens.join(" "),
        must: constraints,
        table_filter,
    }
}

fn display_name_for_hit(hit: &Hit) -> String {
    let Ok(content_map) =
        serde_json::from_str::<HashMap<String, serde_json::Value>>(&hit.content_json)
    else {
        return format!("ID: {} (parse error)", hit.id);
    };

    let mut keys: Vec<_> = content_map
        .keys()
        .filter(|key| !PICKER_IGNORED_KEYS.contains(&key.as_str()))
        .cloned()
        .collect();
    keys.sort();

    let values = keys
        .iter()
        .filter_map(|key| content_map.get(key))
        .map(json_value_to_string)
        .filter(|value| !value.is_empty())
        .take(1)
        .collect::<Vec<_>>();

    let display_part = values.first().cloned().unwrap_or_default();
    if display_part.is_empty() {
        format!("ID: {}", hit.id)
    } else {
        format!("{} | ID: {}", display_part, hit.id)
    }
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
