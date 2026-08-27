// src/pages/forms/logic.rs
use crate::editor_instance::EditorInstanceId;
use crate::executor::action::AppAction;
use crate::executor::handler::PageActionResult;
use crate::interaction::action::{KeybindAction, KeybindActionBuffer, ResolvedAction};
use crate::navigation::Page;
use crate::pages::forms::FormState;
use crate::pages::forms::runtime;
use crate::pages::forms::scripts;
use crate::pages::forms::scripts::ScriptDependencyCache;
#[cfg(feature = "validation")]
use crate::pages::forms::validation::validate_form_before_save;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::utils::data_converter;
use anyhow::{Context, Result, anyhow};
use common::proto::komp_ac::table_structure::TableStructureResponse;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::HashMap;
use std::sync::Arc;
use tui_pages::canvas::CanvasAction;

/// Names the rows a freshly loaded record links to.
///
/// A loaded record carries foreign keys and nothing else, so each link field is
/// resolved against its target table. A lookup that fails leaves that field
/// showing the bare id rather than failing the load — the record itself is
/// still correct, only its labelling is incomplete.
pub async fn hydrate_link_display(grpc_client: &mut GrpcClient, form_state: &mut FormState) {
    let profile_name = form_state.profile_name.clone();
    for pending in form_state.pending_link_hydrations() {
        let response = grpc_client
            .get_table_data_version(
                profile_name.clone(),
                pending.table_name.clone(),
                pending.id,
                pending.version,
            )
            .await;
        let Ok(response) = response else {
            tracing::debug!(
                "Could not resolve link {}.{} id {} for display",
                profile_name,
                pending.table_name,
                pending.id
            );
            continue;
        };
        form_state.apply_link_hydration(
            pending.field_index,
            &response.row_display_values,
            pending.id,
        );
        form_state.apply_link_projection_hydration(pending.field_index, &response.data);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormOutcome {
    Saved(FormSaveResult),
    Reverted(String),
    InputUpdated,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    NoChange,
    UpdatedExisting,
    CreatedNew(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormSaveResult {
    pub outcome: SaveOutcome,
    pub profile_name: String,
    pub previous_journal_id: Option<i64>,
    pub journal_id: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct FormSaveRequest {
    pub path: String,
    pub editor_instance: EditorInstanceId,
    pub form_state: FormState,
    pub schema: Arc<TableStructureResponse>,
    pub edit_version: u64,
}

#[derive(Debug, Clone)]
pub struct AsyncFormSaveResult {
    pub path: String,
    pub editor_instance: EditorInstanceId,
    pub outcome: SaveOutcome,
    pub edit_version: u64,
    pub id: i64,
    pub row_revision: i64,
    pub total_count: u64,
    pub current_position: u64,
    pub values: Vec<String>,
    pub related_row_cache: HashMap<String, HashMap<String, String>>,
    pub script_dependency_cache: ScriptDependencyCache,
    pub table_column_types: HashMap<String, HashMap<String, String>>,
    pub profile_name: String,
    pub previous_journal_id: Option<i64>,
    pub journal_id: Option<i64>,
}

pub struct AsyncFormSaveFailure {
    pub editor_instance: EditorInstanceId,
    pub error: anyhow::Error,
}

pub type AsyncFormSaveOutcome = std::result::Result<AsyncFormSaveResult, AsyncFormSaveFailure>;

pub struct AsyncFormSaveCompletion {
    pub action_ticket: tui_pages::ActionTicket,
    pub outcome: AsyncFormSaveOutcome,
}

#[derive(Debug)]
struct ComputedPreparationError(String);

impl std::fmt::Display for ComputedPreparationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ComputedPreparationError {}

pub fn is_computed_value_mismatch(error: &anyhow::Error) -> bool {
    has_grpc_error_reason(error, common::grpc_error::COMPUTED_VALUE_MISMATCH_REASON)
}

pub fn is_row_stale(error: &anyhow::Error) -> bool {
    has_grpc_error_reason(error, common::grpc_error::ROW_STALE_REASON)
}

pub fn is_row_id_conflict(error: &anyhow::Error) -> bool {
    has_grpc_error_reason(error, common::grpc_error::ROW_ID_CONFLICT_REASON)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingAccountDetails {
    pub account: String,
    pub existing_prefix: String,
    pub currency: String,
    pub field: String,
}

pub fn missing_account_details(error: &anyhow::Error) -> Option<MissingAccountDetails> {
    let status = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<tonic::Status>())?;
    if status
        .metadata()
        .get(common::grpc_error::ERROR_REASON_METADATA_KEY)?
        != common::grpc_error::ACCOUNT_NOT_FOUND_REASON
    {
        return None;
    }
    let binary = |key| {
        status
            .metadata()
            .get_bin(key)
            .and_then(|value| value.to_bytes().ok())
            .and_then(|value| String::from_utf8(value.to_vec()).ok())
    };
    Some(MissingAccountDetails {
        account: binary(common::grpc_error::ACCOUNT_PATH_METADATA_KEY)?,
        existing_prefix: binary(common::grpc_error::ACCOUNT_PREFIX_METADATA_KEY)
            .unwrap_or_default(),
        currency: status
            .metadata()
            .get(common::grpc_error::ACCOUNT_CURRENCY_METADATA_KEY)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string(),
        field: binary(common::grpc_error::ACCOUNT_FIELD_METADATA_KEY)?,
    })
}

pub fn is_versioned_update_confirmation(error: &anyhow::Error) -> bool {
    has_grpc_error_reason(
        error,
        common::grpc_error::VERSIONED_UPDATE_CONFIRMATION_REASON,
    )
}

pub fn versioned_update_affected_profiles(error: &anyhow::Error) -> Vec<String> {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<tonic::Status>())
        .and_then(|status| {
            status
                .metadata()
                .get(common::grpc_error::AFFECTED_PROFILES_METADATA_KEY)
        })
        .and_then(|value| value.to_str().ok())
        .map(|profiles| {
            profiles
                .split(',')
                .filter(|profile| !profile.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn has_grpc_error_reason(error: &anyhow::Error, expected_reason: &str) -> bool {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<tonic::Status>())
        .and_then(|status| {
            status
                .metadata()
                .get(common::grpc_error::ERROR_REASON_METADATA_KEY)
        })
        .is_some_and(|reason| reason == expected_reason)
}

fn with_latest_row_details(
    error: anyhow::Error,
    form_state: &FormState,
    latest: &HashMap<String, String>,
) -> anyhow::Error {
    let differences = form_state
        .fields
        .iter()
        .zip(form_state.baseline_values.iter())
        .zip(form_state.values.iter())
        .enumerate()
        .filter(|(index, _)| !form_state.is_reference_display(*index))
        .filter_map(|(_, ((field, loaded), edited))| {
            let current = latest.get(&field.data_key).cloned().unwrap_or_default();
            (current != *loaded).then(|| {
                if edited == loaded {
                    format!(
                        "{}: loaded {:?}, server now has {:?}",
                        field.original_display_name, loaded, current
                    )
                } else {
                    format!(
                        "{}: loaded {:?}, server now has {:?}, your edit is {:?}",
                        field.original_display_name, loaded, current, edited
                    )
                }
            })
        })
        .collect::<Vec<_>>();

    if differences.is_empty() {
        error
    } else {
        error.context(format!(
            "The latest server row differs in these fields:\n{}",
            differences.join("\n")
        ))
    }
}

async fn enrich_stale_error(
    grpc_client: &mut GrpcClient,
    form_state: &FormState,
    error: anyhow::Error,
) -> anyhow::Error {
    if !is_row_stale(&error) || form_state.id <= 0 {
        return error;
    }

    match grpc_client
        .get_table_data(
            form_state.profile_name.clone(),
            form_state.table_name.clone(),
            form_state.id,
        )
        .await
    {
        Ok(response) => with_latest_row_details(error, form_state, &response.data),
        Err(_) => error,
    }
}

pub fn is_computed_preparation_error(error: &anyhow::Error) -> bool {
    error
        .chain()
        .any(|cause| cause.downcast_ref::<ComputedPreparationError>().is_some())
}

async fn persist_form_state(
    grpc_client: &mut GrpcClient,
    form_state: &mut FormState,
    schema: &TableStructureResponse,
) -> Result<(SaveOutcome, Option<i64>)> {
    if !form_state.has_unsaved_changes {
        return Ok((SaveOutcome::NoChange, None));
    }

    if form_state.table_name == "ledger_accounts" {
        if !is_new_entry(form_state) {
            return Err(anyhow!("Existing ledger accounts cannot be changed"));
        }
        let value = |data_key: &str| {
            form_state
                .fields
                .iter()
                .position(|field| field.data_key == data_key)
                .and_then(|index| form_state.values.get(index))
                .cloned()
                .unwrap_or_default()
        };
        let account_path = value("account");
        let currency = value("denomination_currency");
        let account = grpc_client
            .ensure_account(form_state.profile_name.clone(), account_path, currency)
            .await
            .context("Failed to create account")?;
        let response = grpc_client
            .get_table_data(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                account.id,
            )
            .await;
        let refreshed_count = grpc_client
            .get_table_data_count(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
            )
            .await
            .unwrap_or_else(|_| form_state.total_count.saturating_add(1));
        if form_state.uses_ordinal_navigation() {
            form_state.total_count = refreshed_count;
            form_state.current_position = refreshed_count.max(1);
        } else {
            let account_id =
                u64::try_from(account.id).context("Server returned a negative account row id")?;
            form_state.total_count = form_state.total_count.max(account_id);
            form_state.current_position = account_id;
        }
        if let Ok(response) = response {
            let loaded_position = form_state.current_position;
            form_state
                .update_from_response(super::LoadedFormRecord::from_table_response(
                    response,
                    loaded_position,
                ))
                .map_err(anyhow::Error::msg)?;
        } else {
            form_state.id = account.id;
            form_state.row_revision = 0;
            for (data_key, saved_value) in [
                ("account", account.account),
                ("denomination_currency", account.denomination_currency),
            ] {
                if let Some(index) = form_state
                    .fields
                    .iter()
                    .position(|field| field.data_key == data_key)
                    && let Some(value) = form_state.values.get_mut(index)
                {
                    *value = saved_value;
                }
            }
            form_state.has_unsaved_changes = false;
        }
        return Ok((SaveOutcome::CreatedNew(account.id), None));
    }

    #[cfg(feature = "validation")]
    validate_form_before_save(form_state)?;

    let profile_name = form_state.profile_name.clone();
    let table_name = form_state.table_name.clone();
    let data_map: HashMap<String, String> = form_state
        .canonical_row_data()
        .map_err(|error| anyhow!(error))?;

    let converted_data = data_converter::convert_and_validate_data(&data_map, schema)
        .map_err(|user_error| anyhow!(user_error))?;

    let is_new_entry = is_new_entry(form_state);

    let (outcome, journal_id) = if is_new_entry {
        let operation = form_state.post_operation();
        let response = grpc_client
            .post_table_data(
                profile_name.clone(),
                table_name.clone(),
                converted_data,
                operation,
            )
            .await
            .context("Failed to post new table data")?;

        if response.success {
            form_state.pending_post_operation = None;
            form_state.id = response.inserted_id;
            form_state.row_revision = response.row_revision;
            if !form_state.uses_ordinal_navigation() {
                let inserted_id = u64::try_from(response.inserted_id)
                    .context("Server returned a negative inserted row id")?;
                form_state.total_count = form_state.total_count.max(inserted_id);
                form_state.current_position = inserted_id;
            } else {
                form_state.total_count += 1;
                form_state.current_position = form_state.total_count;
            }
            form_state.loaded_position = form_state.current_position;
            form_state.has_unsaved_changes = false;
            (
                SaveOutcome::CreatedNew(response.inserted_id),
                response.journal_id,
            )
        } else {
            return Err(anyhow!(
                "Server failed to insert data: {}",
                response.message
            ));
        }
    } else {
        if form_state.id == 0 {
            return Err(anyhow!(
                "Cannot update record: ID is 0, but not classified as new entry."
            ));
        }
        let update_result = if form_state.confirm_versioned_update {
            grpc_client
                .put_table_data_confirmed(
                    profile_name.clone(),
                    table_name.clone(),
                    form_state.id,
                    converted_data,
                    form_state.row_revision,
                    form_state.confirmed_affected_profiles.clone(),
                )
                .await
        } else {
            grpc_client
                .put_table_data(
                    profile_name.clone(),
                    table_name.clone(),
                    form_state.id,
                    converted_data,
                    form_state.row_revision,
                )
                .await
        }
        .context("Failed to put (update) table data");
        let response = match update_result {
            Ok(result) => result,
            Err(error) => return Err(enrich_stale_error(grpc_client, form_state, error).await),
        };

        if response.success {
            form_state.confirm_versioned_update = false;
            form_state.confirmed_affected_profiles.clear();
            form_state.row_revision = response.row_revision;
            form_state.has_unsaved_changes = false;
            (SaveOutcome::UpdatedExisting, response.journal_id)
        } else {
            return Err(anyhow!(
                "Server failed to update data: {}",
                response.message
            ));
        }
    };

    Ok((outcome, journal_id))
}

fn is_new_entry(form_state: &FormState) -> bool {
    form_state.id == 0
        || (form_state.total_count > 0 && form_state.current_position > form_state.total_count)
        || (form_state.total_count == 0 && form_state.current_position == 1)
}

pub fn build_save_request(app_state: &mut AppState, path: &str) -> Result<Option<FormSaveRequest>> {
    let editor_instance = app_state.editor_instance_for_path(path);
    let (cache_key, table_name, form_state, edit_version) = {
        let Some(form_state) = app_state
            .editor_for_instance(&editor_instance)
            .map(|editor| editor.data_provider_mut())
        else {
            return Ok(None);
        };

        if !form_state.has_unsaved_changes {
            return Ok(None);
        }
        if is_new_entry(form_state) && form_state.pending_post_operation.is_none() {
            form_state.post_operation();
        }

        (
            format!("{}.{}", form_state.profile_name, form_state.table_name),
            form_state.table_name.clone(),
            form_state.clone(),
            form_state.edit_version,
        )
    };
    let schema = app_state
        .schema_cache
        .get(&cache_key)
        .cloned()
        .ok_or_else(|| {
            anyhow!(
                "Schema for table '{}' not found in cache. Cannot save.",
                table_name
            )
        })?;

    Ok(Some(FormSaveRequest {
        path: path.to_string(),
        editor_instance,
        form_state,
        schema,
        edit_version,
    }))
}

pub async fn execute_save_request(
    request: FormSaveRequest,
    grpc_client: &mut GrpcClient,
) -> Result<AsyncFormSaveResult> {
    let mut form_state = request.form_state;
    let previous_journal_id = form_state.journal_id;
    if !form_state.table_scripts.is_empty() {
        scripts::refresh_script_context(grpc_client, &mut form_state)
            .await
            .map_err(|error| anyhow::Error::new(ComputedPreparationError(error.to_string())))?;
        scripts::recompute_script_fields(&mut form_state, true)
            .map_err(|error| anyhow::Error::new(ComputedPreparationError(error)))?;
    }

    let (outcome, journal_id) =
        persist_form_state(grpc_client, &mut form_state, request.schema.as_ref()).await?;

    Ok(AsyncFormSaveResult {
        path: request.path,
        editor_instance: request.editor_instance,
        outcome,
        edit_version: request.edit_version,
        id: form_state.id,
        row_revision: form_state.row_revision,
        total_count: form_state.total_count,
        current_position: form_state.current_position,
        values: form_state.values,
        related_row_cache: form_state.related_row_cache,
        script_dependency_cache: form_state.script_dependency_cache,
        table_column_types: form_state.table_column_types,
        profile_name: form_state.profile_name,
        previous_journal_id,
        journal_id,
    })
}

pub async fn save(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut GrpcClient,
) -> Result<Option<FormSaveResult>> {
    let editor_instance = app_state.editor_instance_for_path(path);
    let (schema, profile_name) = if let Some(fs) = app_state.form_state_for_path_ref(path) {
        let cache_key = format!("{}.{}", fs.profile_name, fs.table_name);
        let schema = app_state
            .schema_cache
            .get(&cache_key)
            .cloned()
            .ok_or_else(|| {
                anyhow!(
                    "Schema for table '{}' not found in cache. Cannot save.",
                    fs.table_name
                )
            })?;
        (schema, fs.profile_name.clone())
    } else {
        return Ok(None);
    };

    if let Some(editor) = app_state.editor_for_path(path) {
        runtime::refresh_computed_form(grpc_client, editor, true).await?;
    }

    let (outcome, saved_row) = if let Some(fs) = app_state.form_state_for_path(path) {
        let previous_journal_id = fs.journal_id;
        let (outcome, journal_id) = persist_form_state(grpc_client, fs, schema.as_ref()).await?;
        let saved_row = if matches!(outcome, SaveOutcome::NoChange) {
            None
        } else {
            fs.journal_id = journal_id;
            fs.sync_baseline();
            Some((fs.id, previous_journal_id, journal_id))
        };
        (outcome, saved_row)
    } else {
        (SaveOutcome::NoChange, None)
    };

    let Some((saved_id, previous_journal_id, journal_id)) = saved_row else {
        app_state.clear_form_draft_for_current_row(path);
        return Ok(None);
    };
    for (instance, editor) in &mut app_state.form_editor {
        if instance == &editor_instance || instance.path() != path {
            continue;
        }

        let form_state = editor.data_provider_mut();
        if form_state.has_unsaved_changes || form_state.id != saved_id {
            continue;
        }
        form_state.journal_id = journal_id;
    }

    app_state.clear_form_draft_for_current_row(path);
    Ok(Some(FormSaveResult {
        outcome,
        profile_name,
        previous_journal_id,
        journal_id,
    }))
}

pub async fn revert(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut GrpcClient,
) -> Result<String> {
    let mut clear_draft = false;
    let mut refresh_computed = false;
    let message = if let Some(fs) = app_state.form_state_for_path(path) {
        if fs.id == 0
            || (fs.total_count > 0 && fs.current_position > fs.total_count)
            || (fs.total_count == 0 && fs.current_position == 1)
        {
            fs.begin_new_row();
            clear_draft = true;
            refresh_computed = true;
            "New entry cleared".to_string()
        } else {
            if (fs.current_position == 0 || fs.current_position > fs.total_count)
                && fs.total_count == 0
            {
                fs.begin_new_row();
                clear_draft = true;
                refresh_computed = true;
                "No saved data to revert to; form cleared.".to_string()
            } else {
                if fs.current_position == 0 || fs.current_position > fs.total_count {
                    fs.current_position = 1;
                }
                if !fs.uses_ordinal_navigation() {
                    let response = grpc_client
                        .get_table_data(fs.profile_name.clone(), fs.table_name.clone(), fs.id)
                        .await?;
                    let row_id = u64::try_from(fs.id).context("Stored row id is negative")?;
                    fs.update_from_response(super::LoadedFormRecord::from_table_response(
                        response, row_id,
                    ))
                    .map_err(anyhow::Error::msg)?;
                    crate::pages::forms::logic::hydrate_link_display(grpc_client, fs).await;
                    crate::services::ui_service::UiService::refresh_child_reference_counts(
                        grpc_client,
                        fs,
                    )
                    .await?;
                } else {
                    crate::services::ui_service::UiService::load_table_data_by_position(
                        grpc_client,
                        fs,
                    )
                    .await?;
                }
                clear_draft = true;
                refresh_computed = true;
                "Changes discarded, reloaded last saved version".to_string()
            }
        }
    } else {
        "Nothing to revert".to_string()
    };

    if clear_draft {
        app_state.clear_form_draft_for_current_row(path);
    }
    if refresh_computed {
        let _ = runtime::schedule_full_computed_refresh(grpc_client, app_state, path);
    }
    Ok(message)
}

/// Pure decision and high-level orchestration for saving.
pub async fn handle_save_signal(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut GrpcClient,
) -> Result<FormOutcome> {
    let Some(result) = save(app_state, path, grpc_client).await? else {
        return Ok(FormOutcome::None);
    };
    Ok(FormOutcome::Saved(result))
}

/// Pure decision and high-level orchestration for reverting.
pub async fn handle_revert_signal(
    app_state: &mut AppState,
    path: &str,
    grpc_client: &mut GrpcClient,
) -> Result<FormOutcome> {
    let msg = revert(app_state, path, grpc_client).await?;
    Ok(FormOutcome::Reverted(msg))
}

pub async fn handle_action(
    action: &str,
    form_state: &mut FormState,
    _grpc_client: &mut GrpcClient,
    ideal_cursor_column: &mut usize,
) -> Result<String> {
    if form_state.has_unsaved_changes() {
        return Ok(crate::tr!("status-unsaved-changes"));
    }

    match action {
        "previous_entry" => step_entry(form_state, -1, ideal_cursor_column),
        "next_entry" => step_entry(form_state, 1, ideal_cursor_column),
        _ => return Err(anyhow!("Unknown form action: {}", action)),
    }

    Ok(String::new())
}

pub fn handle_form_action(
    action: &ResolvedAction,
    path: &str,
    state: &AppState,
) -> PageActionResult {
    if matches!(action, ResolvedAction::Keybind(KeybindAction::ArchiveEntry)) {
        let Some(form) = state.form_state_for_path_ref(path) else {
            return PageActionResult::none();
        };
        if form.id <= 0 {
            return PageActionResult::app(AppAction::ShowDialog {
                title: "Archive entry".to_string(),
                message: "Only a saved row can be archived.".to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: crate::ui::handlers::context::DialogPurpose::SaveFormFailed,
            });
        }
        return PageActionResult::app(AppAction::ConfirmArchiveFormRow {
            path: path.to_string(),
        });
    }
    if matches!(action, ResolvedAction::Keybind(KeybindAction::DeleteEntry)) {
        let Some(form) = state.form_state_for_path_ref(path) else {
            return PageActionResult::none();
        };
        if form.id <= 0 {
            return PageActionResult::app(AppAction::ShowDialog {
                title: "Delete entry".to_string(),
                message: "No saved row is loaded.".to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: crate::ui::handlers::context::DialogPurpose::SaveFormFailed,
            });
        }
        return PageActionResult::app(AppAction::ConfirmDeleteFormRow {
            path: path.to_string(),
            record_id: form.id,
        });
    }

    let has_unsaved_changes = state
        .form_state_for_path_ref(path)
        .is_some_and(|form| form.has_unsaved_changes());

    handle_form_action_with_unsaved_state(action, path, has_unsaved_changes)
}

pub fn archive_confirmation_message(form: &FormState) -> String {
    const DISPLAYED_FIELDS: usize = 6;
    const DISPLAYED_VALUE_CHARS: usize = 60;

    let mut saved_fields = form
        .fields
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            !form.is_reference_display(*index)
                && !form.is_child_reference(*index)
                && !form.quantity_ledger_fields.contains(index)
        })
        .map(|(index, field)| {
            let saved_value = form
                .baseline_values
                .get(index)
                .map(String::as_str)
                .unwrap_or_default();
            let display_value = if form.values.get(index).map(String::as_str) == Some(saved_value) {
                form.get_display_value_for_field(index)
            } else {
                saved_value
            };
            let display_value = display_value.replace(['\n', '\r'], " ");
            let mut characters = display_value.chars();
            let shortened = characters
                .by_ref()
                .take(DISPLAYED_VALUE_CHARS)
                .collect::<String>();
            let value = if characters.next().is_some() {
                format!("{shortened}…")
            } else if shortened.is_empty() {
                "(empty)".to_string()
            } else {
                shortened
            };
            format!("{}: {value}", field.original_display_name)
        })
        .collect::<Vec<_>>();

    let hidden_count = saved_fields.len().saturating_sub(DISPLAYED_FIELDS);
    saved_fields.truncate(DISPLAYED_FIELDS);
    if hidden_count > 0 {
        saved_fields.push(format!("… and {hidden_count} more field(s)"));
    }

    let scope = if form.is_global {
        "Global".to_string()
    } else {
        format!("Profile {}", form.profile_name)
    };
    let saved_data = if saved_fields.is_empty() {
        "(no displayable fields)".to_string()
    } else {
        saved_fields.join("\n")
    };
    let unsaved_note = if form.has_unsaved_changes() {
        "\n\nUnsaved edits are not included; the last saved data shown above will be archived."
    } else {
        ""
    };

    format!(
        "Archive the current saved version?\n\nTable: {}\nRow: {}\nScope: {}\n\nSaved data:\n{}{}\n\nExisting references keep this archived version. New references use the next version.",
        form.table_name, form.id, scope, saved_data, unsaved_note
    )
}

pub fn handle_form_action_with_unsaved_state(
    action: &ResolvedAction,
    path: &str,
    has_unsaved_changes: bool,
) -> PageActionResult {
    let app_action = match action {
        ResolvedAction::Keybind(KeybindAction::Save) => Some(AppAction::FormSave {
            path: path.to_string(),
        }),
        ResolvedAction::Keybind(KeybindAction::SaveAndNextEntry) => {
            Some(AppAction::FormSaveAndChangePosition {
                path: path.to_string(),
                delta: 1,
            })
        }
        ResolvedAction::Keybind(KeybindAction::Revert) => Some(AppAction::FormRevert {
            path: path.to_string(),
        }),
        ResolvedAction::Keybind(KeybindAction::RevertAndPreviousEntry) => {
            Some(AppAction::FormRevertAndChangePosition {
                path: path.to_string(),
                delta: -1,
            })
        }
        ResolvedAction::Keybind(KeybindAction::NextEntry) => Some(AppAction::FormChangePosition {
            path: path.to_string(),
            delta: 1,
        }),
        ResolvedAction::Keybind(KeybindAction::PreviousEntry) => {
            Some(AppAction::FormChangePosition {
                path: path.to_string(),
                delta: -1,
            })
        }
        ResolvedAction::Keybind(KeybindAction::GoToDefinition) => {
            Some(AppAction::FormGoToDefinition {
                path: path.to_string(),
            })
        }
        ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)) => Some(
            crate::pages::unsaved_close::close_buffer_or_confirm(has_unsaved_changes),
        ),
        _ => None,
    };

    if let Some(
        AppAction::FormChangePosition { delta, .. }
        | AppAction::FormSaveAndChangePosition { delta, .. }
        | AppAction::FormRevertAndChangePosition { delta, .. },
    ) = &app_action
    {
        tracing::info!(
            target: "form_entry_navigation",
            "form navigation requested: path={} delta={}",
            path,
            delta
        );
    }

    PageActionResult::from(app_action)
}

fn step_entry(form_state: &mut FormState, delta: i32, ideal_cursor_column: &mut usize) {
    if delta > 0 {
        if form_state.current_position <= form_state.total_count {
            form_state.current_position += 1;
            *ideal_cursor_column = 0;
        } else if form_state.active_filter.is_some() && form_state.total_count > 0 {
            form_state.current_position = 1;
            *ideal_cursor_column = 0;
        }
    } else if delta < 0 && form_state.current_position > 1 {
        form_state.current_position -= 1;
        *ideal_cursor_column = 0;
    }
}

fn should_full_refresh_for_canvas_action(
    editor: &tui_pages::canvas::FormEditor<FormState>,
    action: &CanvasAction,
) -> bool {
    let current_field = editor.current_field();
    let current_field_is_link = editor.data_provider().is_link_field(current_field);

    matches!(
        action,
        CanvasAction::Intent(tui_pages::InteractionIntent::Select)
    ) || (current_field_is_link
        && matches!(
            action,
            CanvasAction::NextField
                | CanvasAction::PrevField
                | CanvasAction::MoveUp
                | CanvasAction::MoveDown
                | CanvasAction::MoveFirstLine
                | CanvasAction::MoveLastLine
                | CanvasAction::ExitEditMode
        ))
}

fn should_local_recompute_for_canvas_action(action: &CanvasAction) -> bool {
    action.is_editing_action()
}

fn should_flush_debounced_recompute_for_canvas_action(action: &CanvasAction) -> bool {
    matches!(
        action,
        CanvasAction::NextField
            | CanvasAction::PrevField
            | CanvasAction::MoveUp
            | CanvasAction::MoveDown
            | CanvasAction::MoveLeft
            | CanvasAction::MoveRight
            | CanvasAction::MoveFirstLine
            | CanvasAction::MoveLastLine
            | CanvasAction::ExitEditMode
    )
}

fn should_full_refresh_for_key_event(
    editor: &tui_pages::canvas::FormEditor<FormState>,
    event: &KeyEvent,
) -> bool {
    let current_field = editor.current_field();
    if !editor.data_provider().is_link_field(current_field) {
        return false;
    }

    matches!(
        event.code,
        KeyCode::Tab | KeyCode::BackTab | KeyCode::Esc | KeyCode::Up | KeyCode::Down
    )
}

fn should_local_recompute_for_key_event(event: &KeyEvent) -> bool {
    matches!(event.code, KeyCode::Backspace | KeyCode::Delete)
        || matches!(event.code, KeyCode::Char(_))
            && !event.modifiers.contains(KeyModifiers::CONTROL)
}

fn should_flush_debounced_recompute_for_key_event(event: &KeyEvent) -> bool {
    matches!(
        event.code,
        KeyCode::Tab | KeyCode::BackTab | KeyCode::Esc | KeyCode::Up | KeyCode::Down
    )
}

pub fn handle_canvas_side_effects(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    path: &str,
    action: &CanvasAction,
) {
    let (should_full_refresh, should_flush_debounce, local_recompute) =
        if let Some(editor) = state.editor_for_path(path) {
            let current_field = editor.current_field();
            let should_full_refresh = should_full_refresh_for_canvas_action(editor, action);
            let should_flush_debounce =
                !should_full_refresh && should_flush_debounced_recompute_for_canvas_action(action);
            let should_local_recompute =
                !should_full_refresh && should_local_recompute_for_canvas_action(action);
            let should_clear_dependents = should_local_recompute
                || matches!(
                    action,
                    CanvasAction::Intent(tui_pages::InteractionIntent::Select)
                );
            if should_clear_dependents {
                let form_state = editor.data_provider_mut();
                scripts::clear_dependent_script_fields(form_state, current_field);
            }
            let local_recompute = if should_local_recompute {
                let form_state = editor.data_provider_mut();
                let version = form_state.next_computed_recompute_version();
                Some((version, form_state.clone()))
            } else {
                None
            };
            (should_full_refresh, should_flush_debounce, local_recompute)
        } else {
            return;
        };

    if should_full_refresh {
        let _ = runtime::schedule_full_computed_refresh(grpc, state, path);
    } else if should_flush_debounce {
        let _ = runtime::flush_debounced_local_recompute(state, path);
    } else if let Some((version, snapshot)) = local_recompute {
        let editor_instance = state.editor_instance_for_path(path);
        runtime::schedule_debounced_local_recompute(
            state,
            path.to_string(),
            editor_instance,
            snapshot,
            version,
        );
    }
}

pub fn handle_canvas_side_effects_for_page(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    page: &Page,
    action: &CanvasAction,
) {
    if let Page::Form(path) = page {
        handle_canvas_side_effects(state, grpc, path, action);
    }
}

pub fn handle_form_content_changed(state: &mut AppState, path: &str, changed_field: usize) {
    let Some((version, snapshot)) = state.editor_for_path(path).map(|editor| {
        let form_state = editor.data_provider_mut();
        scripts::clear_dependent_script_fields(form_state, changed_field);
        let version = form_state.next_computed_recompute_version();
        (version, form_state.clone())
    }) else {
        return;
    };

    let editor_instance = state.editor_instance_for_path(path);
    runtime::schedule_debounced_local_recompute(
        state,
        path.to_string(),
        editor_instance,
        snapshot,
        version,
    );
}

pub fn handle_form_editor_hook_change(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    path: &str,
    changed_field: usize,
    content_changed: bool,
    field_changed: bool,
) {
    let field_was_link = state
        .editor_for_path_ref(path)
        .is_some_and(|editor| editor.data_provider().is_link_field(changed_field));

    if content_changed {
        handle_form_content_changed(state, path, changed_field);
    }

    if field_changed {
        if field_was_link {
            let _ = runtime::schedule_full_computed_refresh(grpc, state, path);
        } else {
            let _ = runtime::flush_debounced_local_recompute(state, path);
        }
    }
}

pub fn handle_key_side_effects(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    path: &str,
    event: &KeyEvent,
) {
    let (should_full_refresh, should_flush_debounce, local_recompute) =
        if let Some(editor) = state.editor_for_path(path) {
            let current_field = editor.current_field();
            let should_full_refresh = should_full_refresh_for_key_event(editor, event);
            let should_flush_debounce =
                !should_full_refresh && should_flush_debounced_recompute_for_key_event(event);
            let should_local_recompute =
                !should_full_refresh && should_local_recompute_for_key_event(event);
            let local_recompute = if should_local_recompute {
                let form_state = editor.data_provider_mut();
                scripts::clear_dependent_script_fields(form_state, current_field);
                let version = form_state.next_computed_recompute_version();
                Some((version, form_state.clone()))
            } else {
                None
            };
            (should_full_refresh, should_flush_debounce, local_recompute)
        } else {
            return;
        };

    if should_full_refresh {
        let _ = runtime::schedule_full_computed_refresh(grpc, state, path);
    } else if should_flush_debounce {
        let _ = runtime::flush_debounced_local_recompute(state, path);
    } else if let Some((version, snapshot)) = local_recompute {
        let editor_instance = state.editor_instance_for_path(path);
        runtime::schedule_debounced_local_recompute(
            state,
            path.to_string(),
            editor_instance,
            snapshot,
            version,
        );
    }
}

/// This is the entry point for side effects.
/// It handles state mutations and async gRPC orchestration.
pub fn handle_side_effect(
    state: &mut crate::state::app::state::AppState,
    grpc: &mut crate::services::grpc_client::GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
    intent: AppAction,
    action_ticket: tui_pages::ActionTicket,
) -> tui_pages::ActionExecution {
    match intent {
        AppAction::FormSave { path } => {
            return crate::pages::forms::event::schedule_save_form(
                state,
                grpc,
                &path,
                action_ticket,
            );
        }
        AppAction::FormSaveAndChangePosition { path, delta } => {
            let saved = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current()
                    .block_on(crate::pages::forms::event::save_form(state, &path, grpc))
            });
            if let Err(error) = saved {
                state.interaction.command_message =
                    crate::tr!("status-save-failed", "error" => error.to_string());
                if is_row_stale(&error) {
                    crate::dialog::functions::show_dialog(
                        orchestrator,
                        &crate::tr!("dialog-row-stale-title"),
                        &format!("{:#}", error),
                        vec![crate::tr!("common-ok")],
                        crate::ui::handlers::context::DialogPurpose::RowStale,
                    );
                }
                return tui_pages::ActionExecution::Failed;
            } else {
                change_position(state, &path, delta);
            }
        }
        AppAction::FormRevert { path } => {
            let reverted = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current()
                    .block_on(crate::pages::forms::event::revert_form(state, &path, grpc))
            });
            if reverted.is_err() {
                return tui_pages::ActionExecution::Failed;
            }
        }
        AppAction::FormRevertAndChangePosition { path, delta } => {
            let reverted = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current()
                    .block_on(crate::pages::forms::event::revert_form(state, &path, grpc))
            });
            if reverted.is_err() {
                return tui_pages::ActionExecution::Failed;
            }
            change_position(state, &path, delta);
        }
        AppAction::FormChangePosition { path, delta } => {
            let will_change_position = state.form_state_for_path_ref(&path).is_some_and(|fs| {
                delta > 0 && fs.current_position <= fs.total_count
                    || delta > 0
                        && fs.active_filter.is_some()
                        && fs.total_count > 0
                        && fs.current_position > fs.total_count
                    || delta < 0 && fs.current_position > 1
            });
            if will_change_position {
                state.cache_form_draft_for_path(&path);
            }
            change_position(state, &path, delta);
        }
        AppAction::FormFetchData { path } => {
            if state.form_state_for_path_ref(&path).is_some() {
                {
                    let Some(fs) = state.form_state_for_path(&path) else {
                        return tui_pages::ActionExecution::Completed;
                    };
                    let loaded = tokio::task::block_in_place(|| {
                        tokio::runtime::Handle::current().block_on(async {
                            if fs.active_filter.is_some() {
                                crate::services::ui_service::UiService::load_table_data_by_position(
                                    grpc, fs,
                                )
                                .await
                            } else {
                                let delta = if fs.id == 0
                                    || fs.current_position < fs.loaded_position
                                {
                                    -1
                                } else {
                                    1
                                };
                                crate::services::ui_service::UiService::load_adjacent_table_data(
                                    grpc, fs, delta,
                                )
                                .await
                            }
                        })
                    });
                    if loaded.is_err() {
                        return tui_pages::ActionExecution::Failed;
                    }
                }
                state.apply_form_draft_for_current_row(&path);
                crate::pages::forms::cursor::apply_navigation_cursor(state, &path);
            }
        }
        AppAction::ArchiveFormRow { path, save_after } => {
            let Some(form) = state.form_state_for_path_ref(&path).cloned() else {
                return tui_pages::ActionExecution::Failed;
            };
            let result = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(grpc.archive_table_data(
                    common::proto::komp_ac::tables_data::ArchiveTableDataRequest {
                        profile_name: form.profile_name,
                        table_name: form.table_name,
                        id: form.id,
                        expected_revision: form.row_revision,
                    },
                ))
            });
            match result {
                Ok(response) if response.success => {
                    if let Some(form) = state.form_state_for_path(&path) {
                        form.row_revision = response.row_revision;
                    }
                    state.interaction.command_message = format!(
                        "Archived current version for profiles: {}",
                        if response.affected_profiles.is_empty() {
                            "none".to_string()
                        } else {
                            response.affected_profiles.join(", ")
                        }
                    );
                    if save_after {
                        return crate::pages::forms::event::schedule_save_form(
                            state,
                            grpc,
                            &path,
                            action_ticket,
                        );
                    }
                }
                Ok(_) => return tui_pages::ActionExecution::Failed,
                Err(error) => {
                    state.interaction.command_message = format!("Archive failed: {error:#}");
                    return tui_pages::ActionExecution::Failed;
                }
            }
        }
        AppAction::TriggerDeleteFormRow { path, record_id } => {
            if !delete_form_row(state, grpc, orchestrator, &path, record_id) {
                return tui_pages::ActionExecution::Failed;
            }
        }
        _ => {}
    }
    tui_pages::ActionExecution::Completed
}

fn delete_form_row(
    state: &mut crate::state::app::state::AppState,
    grpc: &mut crate::services::grpc_client::GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
    path: &str,
    record_id: i64,
) -> bool {
    let Some((profile_name, table_name, position, expected_revision)) =
        state.form_state_for_path_ref(path).map(|fs| {
            (
                fs.profile_name.clone(),
                fs.table_name.clone(),
                fs.current_position,
                fs.row_revision,
            )
        })
    else {
        state.interaction.command_message = "Current form row is not loaded.".to_string();
        return false;
    };

    let delete_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(grpc.delete_table_data(
            profile_name.clone(),
            table_name.clone(),
            record_id,
            expected_revision,
        ))
    });

    match delete_result {
        Ok(response) if response.success => {
            state.clear_form_draft(path, position, record_id);
        }
        Ok(_) => {
            state.interaction.command_message =
                format!("Entry {} was already deleted or not found.", record_id);
            return false;
        }
        Err(error) => {
            let error = if is_row_stale(&error) {
                let latest = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(grpc.get_table_data(
                        profile_name.clone(),
                        table_name.clone(),
                        record_id,
                    ))
                });
                match (state.form_state_for_path_ref(path), latest) {
                    (Some(form_state), Ok(response)) => {
                        with_latest_row_details(error, form_state, &response.data)
                    }
                    _ => error,
                }
            } else {
                error
            };
            state.interaction.command_message =
                format!("Failed to delete entry {}: {}", record_id, error);
            if is_row_stale(&error) {
                crate::dialog::functions::show_dialog(
                    orchestrator,
                    &crate::tr!("dialog-row-stale-title"),
                    &format!("{:#}", error),
                    vec![crate::tr!("common-ok")],
                    crate::ui::handlers::context::DialogPurpose::RowStale,
                );
            }
            return false;
        }
    }

    let reload_result = {
        let Some(form_state) = state.form_state_for_path(path) else {
            return true;
        };
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(async {
                if !form_state.uses_ordinal_navigation() {
                    let mut message =
                        crate::services::ui_service::UiService::load_adjacent_table_data(
                            grpc, form_state, 1,
                        )
                        .await?;
                    if form_state.id == 0 && form_state.total_count > 0 {
                        message = crate::services::ui_service::UiService::load_adjacent_table_data(
                            grpc, form_state, -1,
                        )
                        .await?;
                    }
                    return Ok(message);
                }
                if form_state.active_filter.is_none() {
                    if form_state.total_count <= 1 || position >= form_state.total_count {
                        return crate::services::ui_service::UiService::load_last_table_data(
                            grpc, form_state,
                        )
                        .await;
                    }
                    form_state.current_position = position;
                    return crate::services::ui_service::UiService::load_table_data_by_position(
                        grpc, form_state,
                    )
                    .await;
                }
                let total_count =
                    crate::services::ui_service::UiService::refresh_form_count(grpc, form_state)
                        .await?;
                if total_count == 0 {
                    form_state.current_position = 1;
                } else if position > total_count {
                    form_state.current_position = total_count;
                } else {
                    form_state.current_position = position;
                }
                crate::services::ui_service::UiService::load_table_data_by_position(
                    grpc, form_state,
                )
                .await
            })
        })
    };

    match reload_result {
        Ok(message) => {
            crate::pages::forms::cursor::apply_navigation_cursor(state, path);
            state.interaction.command_message = format!("Deleted entry {}. {}", record_id, message);
        }
        Err(error) => {
            state.interaction.command_message = format!(
                "Deleted entry {}, but failed to reload table {}.{}: {}",
                record_id, profile_name, table_name, error
            );
        }
    }
    true
}

fn change_position(state: &mut crate::state::app::state::AppState, path: &str, delta: i32) {
    if let Some(fs) = state.form_state_for_path(path) {
        let before = fs.current_position;
        if delta > 0 && fs.current_position <= fs.total_count {
            fs.current_position += 1;
        } else if delta > 0
            && fs.active_filter.is_some()
            && fs.total_count > 0
            && fs.current_position > fs.total_count
        {
            fs.current_position = 1;
        } else if delta < 0 && fs.current_position > 1 {
            fs.current_position -= 1;
        }
        tracing::info!(
            target: "form_entry_navigation",
            "form position updated: path={} delta={} before={} after={} total_count={}",
            path,
            delta,
            before,
            fs.current_position,
            fs.total_count
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{
        archive_confirmation_message, handle_form_action, handle_form_content_changed, step_entry,
    };
    use crate::executor::action::AppAction;
    use crate::interaction::action::{KeybindAction, ResolvedAction};
    use crate::pages::forms::scripts::{
        FormScriptDependency, FormScriptDependencyKind, FormTableScript,
    };
    use crate::pages::forms::{FieldDefinition, FormFilter, FormState};
    use crate::state::app::state::AppState;
    use std::collections::HashMap;

    #[test]
    fn recognizes_computed_value_mismatch_status_through_error_context() {
        let mut status = tonic::Status::failed_precondition("computed value changed");
        status.metadata_mut().insert(
            common::grpc_error::ERROR_REASON_METADATA_KEY,
            tonic::metadata::MetadataValue::from_static(
                common::grpc_error::COMPUTED_VALUE_MISMATCH_REASON,
            ),
        );
        let error = anyhow::Error::new(status).context("save request failed");

        assert!(super::is_computed_value_mismatch(&error));
        assert!(!super::is_computed_value_mismatch(&anyhow::anyhow!(
            "ordinary save failure"
        )));
    }

    #[test]
    fn reads_structured_missing_account_details() {
        let mut status = tonic::Status::not_found("account was not found");
        status.metadata_mut().insert(
            common::grpc_error::ERROR_REASON_METADATA_KEY,
            tonic::metadata::MetadataValue::from_static(
                common::grpc_error::ACCOUNT_NOT_FOUND_REASON,
            ),
        );
        status.metadata_mut().insert_bin(
            common::grpc_error::ACCOUNT_PATH_METADATA_KEY,
            tonic::metadata::MetadataValue::from_bytes(b"133/50/01"),
        );
        status.metadata_mut().insert_bin(
            common::grpc_error::ACCOUNT_PREFIX_METADATA_KEY,
            tonic::metadata::MetadataValue::from_bytes(b"133/50"),
        );
        status.metadata_mut().insert_bin(
            common::grpc_error::ACCOUNT_FIELD_METADATA_KEY,
            tonic::metadata::MetadataValue::from_bytes(b"ucet"),
        );
        status.metadata_mut().insert(
            common::grpc_error::ACCOUNT_CURRENCY_METADATA_KEY,
            "EUR".parse().unwrap(),
        );
        let error = anyhow::Error::new(status).context("save request failed");

        assert_eq!(
            super::missing_account_details(&error),
            Some(super::MissingAccountDetails {
                account: "133/50/01".to_string(),
                existing_prefix: "133/50".to_string(),
                currency: "EUR".to_string(),
                field: "ucet".to_string(),
            })
        );
    }

    fn app_state() -> AppState {
        AppState::new(
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
        )
        .expect("test AppState should initialize")
    }

    fn form_state(total_count: u64, current_position: u64) -> FormState {
        FormState {
            current_position,
            total_count,
            ..FormState::new(
                "profile".to_string(),
                "table".to_string(),
                vec![FieldDefinition {
                    original_display_name: "Name".to_string(),
                    display_name: "Name".to_string(),
                    data_key: "name".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                }],
            )
        }
    }

    #[test]
    fn archive_confirmation_describes_the_saved_row_not_unsaved_edits() {
        let mut form = form_state(1, 1);
        form.id = 42;
        form.baseline_values[0] = "ACME Ltd".to_string();
        form.values[0] = "Unsaved rename".to_string();
        form.has_unsaved_changes = true;

        let message = archive_confirmation_message(&form);

        assert!(message.contains("Table: table"));
        assert!(message.contains("Row: 42"));
        assert!(message.contains("Name: ACME Ltd"));
        assert!(!message.contains("Unsaved rename"));
        assert!(message.contains("Unsaved edits are not included"));
    }

    #[test]
    fn previous_entry_keybind_changes_form_position() {
        let state = app_state();
        let result = handle_form_action(
            &ResolvedAction::Keybind(KeybindAction::PreviousEntry),
            "profile/table",
            &state,
        );

        assert!(matches!(
            result.app_action,
            Some(AppAction::FormChangePosition { delta: -1, .. })
        ));
    }

    #[test]
    fn next_entry_advances_to_new_entry_slot() {
        let mut form_state = form_state(3, 3);
        let mut ideal_cursor_column = 4;

        step_entry(&mut form_state, 1, &mut ideal_cursor_column);

        assert_eq!(form_state.current_position, 4);
        assert_eq!(ideal_cursor_column, 0);
    }

    #[test]
    fn next_from_filtered_new_entry_wraps_to_first_match() {
        let mut form_state = form_state(3, 4);
        form_state.active_filter = Some(FormFilter {
            free_query: "customer".to_string(),
            constraints: Vec::new(),
            order: None,
            locked_values: HashMap::new(),
        });
        let mut ideal_cursor_column = 4;

        step_entry(&mut form_state, 1, &mut ideal_cursor_column);

        assert_eq!(form_state.current_position, 1);
        assert_eq!(ideal_cursor_column, 0);
    }

    #[test]
    fn form_content_change_schedules_debounced_recompute() {
        let mut state = app_state();
        let mut form_state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![
                FieldDefinition {
                    original_display_name: "Input".to_string(),
                    display_name: "Input".to_string(),
                    data_key: "input".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
                FieldDefinition {
                    original_display_name: "Output".to_string(),
                    display_name: "Output".to_string(),
                    data_key: "output".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
            ],
        );
        form_state.set_table_scripts(vec![FormTableScript {
            id: 1,
            target_column: "output".to_string(),
            target_column_type: "text".to_string(),
            script: r#"(steel_get_column "table" "input")"#.to_string(),
            description: String::new(),
            dependencies: vec![FormScriptDependency {
                target_table: "table".to_string(),
                link_column: "table".to_string(),
                name_in_script: "table".to_string(),
                kind: FormScriptDependencyKind::ColumnAccess {
                    column: "input".to_string(),
                },
            }],
            client_evaluable: true,
        }]);
        state.replace_form_editor("profile/table", form_state);

        handle_form_content_changed(&mut state, "profile/table", 0);

        assert!(state.forms_runtime.has_pending_work());
    }
}
