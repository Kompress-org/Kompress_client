use common::proto::kompress::tables_data::{
    DuplicateValueChange, OwnerMovePreview, PutTableDataConfirmedRequest, PutTableDataRequest,
    PutTableDataResponse,
};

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

pub struct AsyncFormSaveCompletion {
    pub action_ticket: tui_pages::ActionTicket,
    pub outcome: AsyncFormSaveOutcome,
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

#[derive(Debug, Clone)]
pub struct SaveReview {
    preview: OwnerMovePreview,
    request: PutTableDataConfirmedRequest,
    edit_version: u64,
}

impl SaveReview {
    pub fn can_confirm(&self, form: &FormState) -> bool {
        !self.preview.preview_token.is_empty()
            && self.edit_version == form.edit_version
            && self.request.update.as_ref().is_some_and(|update| {
                update.id == form.id && update.expected_revision == form.row_revision
            })
    }

    pub fn confirm(mut self, form: &mut FormState) -> bool {
        if !self.can_confirm(form) { return false; }
        self.request.owner_move = Some(common::proto::kompress::tables_data::OwnerMoveReview {
            preview_token: self.preview.preview_token,
            ..Default::default()
        });
        form.confirmed_review = Some(self.request);
        true
    }
}

impl std::fmt::Display for SaveReview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&save_review_message(&self.preview))
    }
}

fn save_review_message(preview: &OwnerMovePreview) -> String {
    use common::proto::kompress::common::{CellValue, cell_value::Kind};

    fn value(cell: Option<&CellValue>) -> String {
        match cell.and_then(|cell| cell.kind.as_ref()) {
            None | Some(Kind::Empty(_)) => "∅".into(),
            Some(Kind::Text(text) | Kind::Decimal(text) | Kind::Temporal(text)) => text.clone(),
            Some(Kind::Boolean(true)) => crate::tr!("common-yes"),
            Some(Kind::Boolean(false)) => crate::tr!("common-no"),
            Some(Kind::Integer(value)) => value.to_string(),
            Some(Kind::Money(money)) => super::conversion_info::money_label(money),
            Some(Kind::Link(link)) => match link.version {
                Some(version) => format!("#{} v{version}", link.id),
                None => format!("#{}", link.id),
            },
        }
    }

    fn change_line(change: &DuplicateValueChange) -> String {
        format!("{}: {} → {}", change.column, value(change.before.as_ref()), value(change.after.as_ref()))
    }

    let mut lines = Vec::new();
    if let Some(owner) = &preview.owner {
        lines.push(format!(
            "{} {}: #{} → #{}", crate::tr!("save-review-owner"), owner.table_name, owner.old_id, owner.new_id
        ));
    }
    if !preview.changes.is_empty() {
        lines.push(crate::tr!("save-review-current"));
        lines.extend(preview.changes.iter().map(change_line));
    }
    if !preview.underlying_copies.is_empty() {
        lines.push(crate::tr!("save-review-copies"));
        lines.extend(preview.underlying_copies.iter().map(change_line));
    }
    for source in &preview.refreshed_sources {
        let position = |version: i64, entry: Option<i64>| match entry {
            Some(id) => format!("v{version} #{id}"),
            None => format!("v{version}"),
        };
        lines.push(format!(
            "{} {} #{}: {} → {}", crate::tr!("save-review-source"), source.column, source.source_id,
            position(source.before_version, source.before_entry_id),
            position(source.after_version, source.after_entry_id),
        ));
    }
    for record in &preview.records {
        lines.push(format!("{} #{}", record.table_name, record.id));
        lines.extend(record.changes.iter().map(change_line));
        if !record.blocked_columns.is_empty() {
            lines.push(crate::tr!("save-review-blocked", "columns" => record.blocked_columns.join(", ")));
        }
    }
    if preview.hidden_records > 0 {
        lines.push(crate::tr!("save-review-hidden", "count" => preview.hidden_records.to_string()));
    }
    lines.join("\n")
}

async fn update_form_row(
    grpc_client: &mut GrpcClient,
    form: &FormState,
    data: HashMap<String, common::proto::kompress::common::CellWrite>,
) -> Result<PutTableDataResponse> {
    let update = PutTableDataRequest {
        profile_name: form.profile_name.clone(),
        table_name: form.table_name.clone(),
        id: form.id,
        data,
        expected_revision: form.row_revision,
    };
    let mut request = PutTableDataConfirmedRequest::default();
    let result = if form.confirm_versioned_update {
        request.expected_affected_profiles = form.confirmed_affected_profiles.clone();
        request.update = Some(update);
        grpc_client.put_table_data_confirmed(request.clone()).await
    } else {
        let result = grpc_client.put_table_data(
            update.profile_name.clone(), update.table_name.clone(), update.id,
            update.data.clone(), update.expected_revision,
        ).await;
        request.update = Some(update);
        result
    };
    let error = match result {
        Err(error) if has_grpc_error_reason(&error, common::grpc_error::REVIEW_REQUIRED_REASON) => error,
        other => return other,
    };
    request.owner_move = Some(Default::default());
    let preview = grpc_client.preview_owner_move(request.clone()).await?;
    Err(error.context(SaveReview { preview, request, edit_version: form.edit_version }))
}

async fn persist_form_state(
    grpc_client: &mut GrpcClient,
    form_state: &mut FormState,
    schema: &TableStructureResponse,
) -> Result<(SaveOutcome, Option<i64>)> {
    if !form_state.has_unsaved_changes && !form_state.has_waiting_conversion() {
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
    let convert = |form: &FormState| {
        let data = form.canonical_row_data().map_err(anyhow::Error::msg)?;
        form.convert_save_data(&data, schema).map_err(anyhow::Error::msg)
    };

    let is_new_entry = is_new_entry(form_state);

    let (outcome, journal_id) = if is_new_entry {
        let converted_data = convert(form_state)?;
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
        let update_result = if let Some(request) = form_state.confirmed_review.take() {
            grpc_client.put_table_data_confirmed(request).await
        } else {
            update_form_row(grpc_client, form_state, convert(form_state)?).await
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
    // A failed refresh must not cause a committed write to be retried.
    match grpc_client.get_table_data(profile_name, table_name, form_state.id).await {
        Ok(response) => {
            let record = super::LoadedFormRecord::from_table_response(response, form_state.current_position);
            if let Err(error) = form_state.update_from_response(record) {
                tracing::warn!("Could not refresh the saved row: {error}");
            } else {
                hydrate_link_display(grpc_client, form_state).await;
            }
        }
        Err(error) => tracing::warn!("Could not refresh the saved row: {error:#}"),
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

        if form_state.is_search { return Ok(None); }
        super::companies::ensure_ready(form_state)?;
        form_state.require_conversion_preview().map_err(anyhow::Error::msg)?;
        if !form_state.has_unsaved_changes && !form_state.has_waiting_conversion() {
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
    let draft_keys = AppState::draft_keys_for_form(&request.path, &form_state);
    let previous_journal_id = form_state.journal_id;
    if form_state.confirmed_review.is_none() {
        form_state.currency_source_links.clear();
        form_state.follow_currency_sources(grpc_client).await?;
    }
    let (outcome, journal_id) =
        persist_form_state(grpc_client, &mut form_state, request.schema.as_ref()).await?;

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
    let (schema, profile_name) = if let Some(fs) = app_state.form_state_for_path_ref(path) {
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
        (schema, fs.profile_name.clone())
    } else {
        return Ok(None);
    };

    if let Some(editor) = app_state.editor_for_path(path) {
        editor.data_provider_mut().currency_source_links.clear();
        editor.data_provider_mut().follow_currency_sources(grpc_client).await?;
    }

    let draft_keys = app_state.form_state_for_path_ref(path)
        .map(|form| AppState::draft_keys_for_form(path, form)).unwrap_or_default();
    let (outcome, saved_row) = if let Some(fs) = app_state.form_state_for_path(path) {
        let previous_journal_id = fs.journal_id;
        let (outcome, journal_id) = persist_form_state(grpc_client, fs, schema.as_ref()).await?;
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
