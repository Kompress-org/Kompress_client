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
    pub draft_keys: Vec<crate::state::app::state::FormDraftKey>,
    pub editor_instance: EditorInstanceId,
    pub outcome: SaveOutcome,
    pub edit_version: u64,
    pub id: i64,
    pub row_revision: i64,
    pub total_count: u64,
    pub current_position: u64,
    pub values: Vec<String>,
    pub stored_row_data: HashMap<String, String>,
    pub related_row_cache: HashMap<String, HashMap<String, String>>,
    pub value_overrides: HashMap<String, scripts::FormOverride>,
    pub script_dependency_cache: ScriptDependencyCache,
    /// Link labels refreshed after the save, e.g. a new conversion proof.
    pub link_display_map: HashMap<usize, String>,
    pub resolved_links: HashMap<String, common::proto::kompress::tables_data::ResolvedTableLink>,
    pub conversion_proofs: HashMap<i64, crate::pages::forms::conversion_info::ProofDetails>,
    pub table_column_types: HashMap<String, HashMap<String, common::field_type::FieldType>>,
    pub profile_name: String,
    pub previous_journal_id: Option<i64>,
    pub journal_id: Option<i64>,
}

pub struct AsyncFormSaveFailure {
    pub editor_instance: EditorInstanceId,
    pub error: anyhow::Error,
}

pub type AsyncFormSaveOutcome = std::result::Result<AsyncFormSaveResult, AsyncFormSaveFailure>;

#[derive(Clone, Debug)]
pub struct RateReview {
    pub id: i64,
    pub revision: i64,
    pub edit_version: u64,
    pub review: common::proto::kompress::tables_data::OwnerMoveReview,
    pub profiles: Vec<String>,
    pub message: String,
    pub change_position: Option<i32>,
}

impl RateReview {
    pub fn show(&self, state: &mut AppState, instance: EditorInstanceId,
        orchestrator: &mut crate::focus_manager::ClientFocusManager, change_position: Option<i32>) {
        state.pending_rate_review = Some((instance, Self { change_position, ..self.clone() }));
        crate::dialog::show_dialog(
            orchestrator, &crate::tr!("conversion-review"), &self.message,
            vec![crate::tr!("common-cancel"), crate::tr!("common-save")],
            crate::ui::handlers::context::DialogPurpose::ConfirmRateReview,
        );
    }

    pub fn matches(&self, form: &FormState) -> bool {
        (form.id, form.row_revision, form.edit_version) == (self.id, self.revision, self.edit_version)
    }
}

impl std::fmt::Display for RateReview {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for RateReview {}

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

pub(crate) fn rate_dependency(error: &anyhow::Error) -> Option<common::proto::kompress::tables_data::RateDependencyBlocker> {
    error.chain().find_map(|cause| {
        common::grpc_error::rate_dependency_blocker(cause.downcast_ref::<tonic::Status>()?)
    })
}

// TODO #40: include dependent calculations in the reviewed save. Until then,
// keep the open draft and let the user inspect the dependency without retrying.
pub(crate) fn show_rate_dependency(
    blocker: common::proto::kompress::tables_data::RateDependencyBlocker,
    state: &mut AppState,
    instance: &EditorInstanceId,
    focus: &mut crate::focus_manager::ClientFocusManager,
) {
    use tui_pages::canvas::{CursorColumnPlacement, place_form_cursor};

    let mut lines = vec![
        crate::tr!("conversion-dependency-blocked"),
        format!("{} · {}", crate::tr!("healthcheck-table"), blocker.table_name),
    ];
    if !blocker.input_column.is_empty() {
        lines.push(format!("{} · {}", crate::tr!("conversion-dependency-input"), blocker.input_column));
    }
    if !blocker.calculation_column.is_empty() {
        lines.push(format!("{} · {}", crate::tr!("conversion-dependency-result"), blocker.calculation_column));
    }
    if let Some(editor) = state.editor_for_instance(instance)
        && editor.data_provider().table_name == blocker.table_name
    {
        let form = editor.data_provider();
        if let Some(script) = form.column_info.get(&blocker.calculation_column)
            .and_then(|column| column.script.as_ref()).filter(|script| !script.formula_preview.is_empty())
        {
            lines.push(script.formula_preview.clone());
        }
        let target = [&blocker.calculation_column, &blocker.input_column].into_iter()
            .find_map(|name| form.fields.iter().position(|field| &field.data_key == name));
        if let Some(index) = target {
            let _ = place_form_cursor(editor, index, CursorColumnPlacement::Start);
        }
    }
    let keep_rate = state.form_state_for_instance_ref(instance).is_some_and(FormState::can_keep_saved_rate);
    lines.push(if keep_rate {
        crate::tr!("conversion-dependency-keep-rate")
    } else {
        crate::tr!("conversion-dependency-next")
    });
    state.interaction.command_message = crate::tr!("conversion-dependency-blocked");
    crate::dialog::show_dialog(
        focus, &crate::tr!("dialog-save-failed-title"), &lines.join("\n"),
        vec![crate::tr!("conversion-back-to-draft")], crate::ui::handlers::context::DialogPurpose::SaveFormFailed,
    );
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
    latest: &common::proto::kompress::tables_data::GetTableDataResponse,
) -> anyhow::Error {
    let mut latest_manual = std::collections::HashSet::new();
    for value in &latest.value_overrides {
        if let Err(message) = common::cell_input::override_source(value) {
            return error.context(message);
        }
        latest_manual.insert(value.column.as_str());
    }
    let differences = form_state
        .fields
        .iter()
        .zip(form_state.baseline_values.iter())
        .zip(form_state.values.iter())
        .enumerate()
        .filter(|(index, _)| !form_state.is_reference_display(*index) && !form_state.is_child_reference(*index))
        .filter_map(|(_, ((field, loaded), edited))| {
            let name = &field.data_key;
            let current = latest.data.get(name).map(String::as_str).unwrap_or_default();
            let was_manual = form_state.baseline_manual.contains_key(name);
            let now_manual = latest_manual.contains(name.as_str());
            let edited_manual = form_state.value_overrides.get(name).is_some_and(|entry| entry.is_manual());
            if current == loaded.as_str() && now_manual == was_manual {
                return None;
            }
            let display = |value: &str, manual: bool| {
                if was_manual == now_manual && was_manual == edited_manual {
                    return format!("{value:?}");
                }
                let mode = if manual {
                    crate::tr!("forms-stale-manual")
                } else {
                    crate::tr!("forms-stale-automatic")
                };
                format!("{value:?} ({mode})")
            };
            let mut detail = format!(
                "{}: loaded {}, server now has {}",
                field.original_display_name, display(loaded, was_manual), display(current, now_manual)
            );
            if edited != loaded || was_manual != edited_manual {
                detail.push_str(&format!(", your edit is {}", display(edited, edited_manual)));
            }
            Some(detail)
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
        Ok(response) => with_latest_row_details(error, form_state, &response),
        Err(_) => error,
    }
}

pub fn is_computed_preparation_error(error: &anyhow::Error) -> bool {
    error
        .chain()
        .any(|cause| cause.downcast_ref::<ComputedPreparationError>().is_some())
}

/// Capture the visible strict fields before fetching any new dependencies.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DisplayedScripts {
    id: i64,
    operation: Option<uuid::Uuid>,
    revision: i64,
    edit_version: u64,
    values: HashMap<String, String>,
}

impl DisplayedScripts {
    fn capture(form: &FormState) -> Result<Self> {
        let mut values = HashMap::new();
        for script in &form.table_scripts {
            if !script.client_evaluable || !script.enforcement.is_strict() {
                continue;
            }
            if let Some((index, field)) = form.fields.iter().enumerate().find(|(index, field)| {
                !form.is_reference_display(*index) && field.data_key == script.target_column
            }) {
                let value = form.canonical_server_value(index, &form.values[index]).map_err(anyhow::Error::msg)?;
                values.insert(field.data_key.clone(), value);
            }
        }
        Ok(Self {
            id: form.id,
            operation: form.pending_post_operation.as_ref().map(|op| op.idempotency_key),
            revision: form.row_revision,
            edit_version: form.edit_version,
            values,
        })
    }
}

#[derive(Clone, Debug)]
pub struct CalculationReview {
    displayed: DisplayedScripts,
    changes: Vec<kompress_app::scripts::ScriptChange>,
}

impl CalculationReview {
    /// Update the preview only for the same draft. The next save still
    /// recalculates and compares every strict result before sending it.
    pub fn approve(&self, form: &mut FormState) -> bool {
        if DisplayedScripts::capture(form).as_ref().ok() != Some(&self.displayed) {
            return false;
        }
        for change in &self.changes {
            let Some(index) = form.fields.iter().enumerate().position(|(index, field)| {
                !form.is_reference_display(index) && field.data_key == change.column
            }) else { return false };
            form.set_field_value_with_mode(index, change.after.clone(), false);
        }
        true
    }
}

impl std::fmt::Display for CalculationReview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", crate::tr!("record-calculation-review"))?;
        for change in &self.changes {
            let label = |value: &str| {
                if value.is_empty() { crate::tr!("record-calculation-blank") }
                else if change.currency.is_empty() { value.to_owned() }
                else { format!("{} {}", value, change.currency) }
            };
            write!(f, "\n{}  {} → {}", change.column, label(&change.before), label(&change.after))?;
        }
        Ok(())
    }
}

impl std::error::Error for CalculationReview {}

async fn persist_form_state(
    grpc_client: &mut GrpcClient,
    form_state: &mut FormState,
    schema: &TableStructureResponse,
    displayed: DisplayedScripts,
) -> Result<(SaveOutcome, Option<i64>)> {
    if !form_state.has_unsaved_changes && !form_state.has_waiting_conversion() && form_state.rate_review.is_none() {
        return Ok((SaveOutcome::NoChange, None));
    }

    if form_state.table_name == "ledger_accounts" {
        return Err(anyhow!("Ledger accounts are created as rows in the profile's account table"));
    }

    super::companies::ensure_ready(form_state)?;
    form_state.require_conversion_preview().map_err(anyhow::Error::msg)?;
    super::revaluation::validate(form_state).map_err(|error| anyhow!(error))?;
    #[cfg(feature = "validation")]
    validate_form_before_save(form_state)?;

    let profile_name = form_state.profile_name.clone();
    let table_name = form_state.table_name.clone();
    let mut data_map: HashMap<String, String> = form_state
        .canonical_row_data()
        .map_err(|error| anyhow!(error))?;
    data_map.extend(form_state.hidden_script_values.clone());
    // The server accepts the write only if it matches its own calculation, so once it
    // succeeds this is the stored row that scripts and links read until the next load.
    let mut saved_row = form_state.script_row_data().map_err(|error| anyhow!(error))?;
    saved_row.extend(form_state.hidden_script_values.clone());

    let converted_data = form_state.convert_save_data(&data_map, schema)
        .map_err(|user_error| anyhow!(user_error))?;

    let changes = kompress_app::scripts::script_changes(&displayed.values, &converted_data, schema)?;
    if !changes.is_empty() {
        return Err(CalculationReview { displayed, changes }.into());
    }

    let is_new_entry = is_new_entry(form_state);

    let (outcome, journal_id) = if is_new_entry {
        let operation = form_state.post_operation();
        let response = grpc_client.post_table_data(profile_name.clone(), table_name.clone(), converted_data, operation).await.context("Failed to post new table data")?;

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
            scripts::initialize_value_overrides(form_state, response.value_overrides).map_err(anyhow::Error::msg)?;
            (
                SaveOutcome::CreatedNew(response.inserted_id),
                super::state::journal_id_from_module_records(&response.module_records),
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
        let update_result = if form_state.needs_rate_review() {
            use common::proto::kompress::tables_data::{PutTableDataConfirmedRequest, PutTableDataRequest};
            let review = form_state.rate_review.take().unwrap_or_default();
            let request = PutTableDataConfirmedRequest {
                update: Some(PutTableDataRequest {
                    profile_name: profile_name.clone(), table_name: table_name.clone(),
                    id: form_state.id, data: converted_data, expected_revision: form_state.row_revision,
                }),
                expected_affected_profiles: form_state.confirmed_affected_profiles.clone(),
                owner_move: Some(review.clone()),
            };
            if review.preview_token.is_empty() {
                let mut pending = RateReview {
                    id: form_state.id, revision: form_state.row_revision, edit_version: form_state.edit_version,
                    review, profiles: form_state.confirmed_affected_profiles.clone(),
                    message: crate::tr!("conversion-review"), change_position: None,
                };
                let preview = match grpc_client.preview_owner_move(request).await {
                    Ok(preview) => preview,
                    Err(error) if is_versioned_update_confirmation(&error) => {
                        pending.profiles = versioned_update_affected_profiles(&error);
                        return Err(error.context(pending));
                    }
                    Err(error) => return Err(enrich_stale_error(grpc_client, form_state, error).await),
                };
                pending.message = super::conversion_info::review_message(form_state, &preview)?;
                if preview.preview_token.is_empty() {
                    return Err(anyhow!(pending.message));
                }
                pending.review.preview_token = preview.preview_token;
                return Err(pending.into());
            }
            grpc_client.put_reviewed_table_data(request).await
        } else if form_state.confirm_versioned_update {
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
            scripts::initialize_value_overrides(form_state, response.value_overrides).map_err(anyhow::Error::msg)?;
            (
                SaveOutcome::UpdatedExisting,
                super::state::journal_id_from_module_records(&response.module_records),
            )
        } else {
            return Err(anyhow!(
                "Server failed to update data: {}",
                response.message
            ));
        }
    };
    saved_row.insert("id".to_string(), form_state.id.to_string());
    saved_row.insert("row_revision".to_string(), form_state.row_revision.to_string());
    form_state.stored_row_data = saved_row;
    form_state.hidden_linked_values.clear();
    if form_state.conversions.iter().any(|entry| !entry.rate_column.is_empty())
        || schema.columns.iter().any(|column| column.generated
        && (column.generated_from == "accounting"
            || common::field_type::FieldType::parse(&column.field_type).is_ok_and(|kind|
                kind.is_money() || kind.link_target() == Some("conversions"))))
    {
        // The row is already saved: a failed refresh only leaves server values stale.
        match grpc_client.get_table_data(profile_name, table_name, form_state.id).await {
            Ok(response) => {
                let record = super::LoadedFormRecord::from_table_response(response, form_state.current_position);
                if let Err(error) = form_state.update_from_response(record) {
                    tracing::debug!("Could not refresh the saved row: {error}");
                }
                hydrate_link_display(grpc_client, form_state).await;
            }
            Err(error) => tracing::debug!("Could not refresh the saved row: {error:#}"),
        }
    }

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

        // A refresh belongs to this attempt only, even when preparation fails.
        let review = form_state.rate_review.take();
        if form_state.is_search { return Ok(None); }
        super::companies::ensure_ready(form_state)?;
        form_state.require_conversion_preview().map_err(anyhow::Error::msg)?;
        if !form_state.has_unsaved_changes && !form_state.has_waiting_conversion() && review.is_none() {
            return Ok(None);
        }
        if is_new_entry(form_state) && form_state.pending_post_operation.is_none() {
            form_state.post_operation();
        }

        let mut draft = form_state.clone();
        draft.rate_review = review;
        (
            format!("{}.{}", form_state.profile_name, form_state.table_name),
            form_state.table_name.clone(),
            draft,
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
    let displayed = DisplayedScripts::capture(&form_state)?;
    let draft_keys = AppState::draft_keys_for_form(&request.path, &form_state);
    let previous_journal_id = form_state.journal_id;
    form_state.currency_source_links.clear();
    form_state.follow_currency_sources(grpc_client).await?;
    crate::pages::forms::logic::load_link_projections(grpc_client, &mut form_state)
        .await
        .map_err(|error| anyhow::Error::new(ComputedPreparationError(error.to_string())))?;
    if !form_state.table_scripts.is_empty() {
        scripts::refresh_script_fields(grpc_client, &mut form_state, true)
            .await
            .map_err(|error| anyhow::Error::new(ComputedPreparationError(error.to_string())))?;
    }

    // Confirmation belongs to the live editor revision that initiated this save.
    form_state.edit_version = request.edit_version;
    let (outcome, journal_id) =
        persist_form_state(grpc_client, &mut form_state, request.schema.as_ref(), displayed).await?;

    Ok(AsyncFormSaveResult {
        path: request.path,
        draft_keys,
        editor_instance: request.editor_instance,
        outcome,
        edit_version: request.edit_version,
        id: form_state.id,
        row_revision: form_state.row_revision,
        total_count: form_state.total_count,
        current_position: form_state.current_position,
        values: form_state.values,
        stored_row_data: form_state.stored_row_data,
        related_row_cache: form_state.related_row_cache,
        value_overrides: form_state.value_overrides,
        script_dependency_cache: form_state.script_dependency_cache,
        link_display_map: form_state.link_display_map,
        resolved_links: form_state.resolved_links,
        conversion_proofs: form_state.conversion_proofs,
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
    let (schema, profile_name, displayed) = if let Some(fs) = app_state.form_state_for_path_ref(path) {
        super::companies::ensure_ready(fs)?;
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
        (schema, fs.profile_name.clone(), DisplayedScripts::capture(fs)?)
    } else {
        return Ok(None);
    };

    if let Some(editor) = app_state.editor_for_path(path) {
        editor.data_provider_mut().currency_source_links.clear();
        editor.data_provider_mut().follow_currency_sources(grpc_client).await?;
        crate::pages::forms::logic::load_link_projections(grpc_client, editor.data_provider_mut())
            .await?;
        runtime::refresh_computed_form(grpc_client, editor, true).await?;
    }

    let draft_keys = app_state.form_state_for_path_ref(path)
        .map(|form| AppState::draft_keys_for_form(path, form)).unwrap_or_default();
    let (outcome, saved_row) = if let Some(fs) = app_state.form_state_for_path(path) {
        let previous_journal_id = fs.journal_id;
        let (outcome, journal_id) = persist_form_state(grpc_client, fs, schema.as_ref(), displayed).await?;
        let saved_row = if matches!(outcome, SaveOutcome::NoChange) {
            None
        } else {
            fs.journal_id = journal_id;
            fs.invalidate_pending_computed_recompute();
            fs.sync_baseline();
            Some((fs.id, previous_journal_id, journal_id))
        };
        (outcome, saved_row)
    } else {
        (SaveOutcome::NoChange, None)
    };

    for key in draft_keys {
        app_state.form_drafts.remove(&key);
    }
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
                    fs.queue_child_reference_counts();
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
    let result = save(app_state, path, grpc_client).await;
    if result.is_err() && let Some(form) = app_state.form_state_for_path(path) {
        form.rate_review = None;
    }
    let Some(result) = result? else {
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
