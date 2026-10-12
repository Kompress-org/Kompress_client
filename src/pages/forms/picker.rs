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

fn next_form_picker_request_id() -> u64 {
    static NEXT_REQUEST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT_REQUEST.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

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

include!("picker/async_search.rs");

include!("picker/selection.rs");

include!("picker/entries.rs");

include!("picker/query.rs");

fn apply_picker_field_filters(
    parsed: &mut ParsedFormPickerQuery,
    filters: &[(String, String, i32)],
) {
    if parsed.target_column.is_some() {
        return;
    }
    parsed.must.extend(
        filters
            .iter()
            .map(|(column, query, mode)| ColumnConstraint {
                column: column.clone(),
                query: query.clone(),
                mode: *mode,
            }),
    );
}

pub fn form_picker_preview(
    app_state: &AppState,
    picker: &PickerData,
) -> Option<tui_pages::canvas::FormEditor<FormState>> {
    let mode = picker.form_mode_ref()?;
    let entry = picker.selected_entry()?;
    let field = |key: &str| {
        entry
            .fields
            .iter()
            .find(|field| field.key == key)
            .map(|field| field.value.as_str())
    };
    let table = field("table")?;
    let path = if table == mode.table_name {
        mode.path.clone()
    } else {
        format!("{}/{}", mode.profile_name, table)
    };
    let source = app_state.form_state_for_path_ref(&path)?;
    let mut form = if source.is_search {
        let session = app_state.form_search.as_ref()?;
        app_state
            .form_state_for_instance_ref(&session.origin_editor)?
            .clone()
    } else {
        source.clone()
    };
    let content = serde_json::from_str::<HashMap<String, String>>(field("form_preview")?).ok()?;
    let mut data = form
        .fields
        .iter()
        .map(|field| {
            let value = content
                .get(&field.data_key)
                .or_else(|| content.get(&field.original_display_name))
                .cloned()
                .unwrap_or_default();
            (field.data_key.clone(), value)
        })
        .collect::<HashMap<_, _>>();
    data.insert("id".to_string(), field("record_id")?.to_string());
    let position = field("record_position")
        .and_then(|value| value.parse::<u64>().ok())
        .or_else(|| field("record_id")?.parse::<u64>().ok())?;
    form.active_filter = None;
    form.update_from_response(super::LoadedFormRecord::from_position_response(
        data, position,
    ))
    .ok()?;
    Some(tui_pages::canvas::FormEditor::new(form))
}

#[cfg(test)]
include!("picker/tests.rs");
