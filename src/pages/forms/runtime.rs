use crate::editor_instance::EditorInstanceId;
use crate::pages::forms::FormState;
use crate::pages::forms::picker::AsyncFormPickerResult;
use crate::pages::forms::scripts::{
    ScriptDependencyCache, apply_computed_field_registration, compute_full_script_update,
    collect_script_field_updates, script_edits_need_hydration,
};
use crate::picker::object::{AsyncAdminObjectPickerRowsResult, AsyncPickerCatalogRefresh};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::Result;
use common::proto::kompress::table_structure::GetTableStructureResponse;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub struct AsyncComputedFieldUpdate {
    pub path: String,
    pub editor_instance: EditorInstanceId,
    pub version: u64,
    pub kind: ComputedFieldUpdateKind,
    pub outcome: std::result::Result<ComputedFieldApplication, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputedFieldUpdateKind {
    Local,
    Hydrated,
}

#[derive(Debug, Clone)]
pub struct ComputedFieldApplication {
    pub row_revision: Option<i64>,
    pub value_overrides: std::collections::HashMap<String, super::scripts::FormOverride>,
    pub hidden_script_values: std::collections::HashMap<String, String>,
    pub linked_values: Option<std::collections::HashMap<String, String>>,
    pub values: Vec<(usize, String)>,
    pub script_dependency_cache: Option<ScriptDependencyCache>,
    pub register_computed_fields: bool,
}

#[derive(Debug, Clone)]
pub struct AsyncProfileSchemaHydrationResult {
    pub profile_name: String,
    pub result: std::result::Result<GetTableStructureResponse, String>,
}

struct AsyncChildCounts {
    editor_instance: EditorInstanceId,
    request: std::sync::Arc<()>,
    row_id: i64,
    counts: Vec<(usize, std::result::Result<u64, String>)>,
}

struct AsyncLinkProjection {
    editor_instance: EditorInstanceId,
    field_index: usize,
    id: i64,
    data: std::result::Result<HashMap<String, String>, String>,
}

struct AsyncConversionPreview {
    editor_instance: EditorInstanceId,
    edit_version: u64,
    amount: usize,
    request: common::proto::kompress::exchange_rates::PreviewDirectConversionRequest,
    result: std::result::Result<common::proto::kompress::exchange_rates::PreviewDirectConversionResponse, String>,
    custom_rate_date: Option<(i64, String)>,
}

struct RefreshedRecord {
    instance: EditorInstanceId,
    profile: String,
    table: String,
    id: i64,
    edit_version: u64,
    result: std::result::Result<FormState, String>,
}

struct AsyncCurrencySources {
    editor_instance: EditorInstanceId,
    edit_version: u64,
    before_values: Vec<String>,
    result: std::result::Result<FormState, String>,
}

const LOCAL_RECOMPUTE_DEBOUNCE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone)]
struct PendingLocalRecompute {
    path: String,
    editor_instance: EditorInstanceId,
    version: u64,
    form_state: FormState,
    ready_at: Instant,
}

pub struct FormRuntime {
    invalidated: HashSet<EditorInstanceId>,
    record_sender: mpsc::UnboundedSender<RefreshedRecord>,
    record_receiver: mpsc::UnboundedReceiver<RefreshedRecord>,
    currency_sender: mpsc::UnboundedSender<AsyncCurrencySources>,
    currency_receiver: mpsc::UnboundedReceiver<AsyncCurrencySources>,
    conversion_preview_sender: mpsc::UnboundedSender<AsyncConversionPreview>,
    conversion_preview_receiver: mpsc::UnboundedReceiver<AsyncConversionPreview>,
    pub(crate) company_sender: mpsc::UnboundedSender<super::companies::SelectionResult>,
    pub(crate) company_receiver: mpsc::UnboundedReceiver<super::companies::SelectionResult>,
    child_count_sender: mpsc::UnboundedSender<AsyncChildCounts>,
    child_count_receiver: mpsc::UnboundedReceiver<AsyncChildCounts>,
    link_projection_sender: mpsc::UnboundedSender<AsyncLinkProjection>,
    link_projection_receiver: mpsc::UnboundedReceiver<AsyncLinkProjection>,
    pub computed_result_sender: mpsc::UnboundedSender<AsyncComputedFieldUpdate>,
    pub computed_result_receiver: mpsc::UnboundedReceiver<AsyncComputedFieldUpdate>,
    pub picker_result_sender: mpsc::UnboundedSender<AsyncFormPickerResult>,
    pub picker_result_receiver: mpsc::UnboundedReceiver<AsyncFormPickerResult>,
    pub admin_picker_row_result_sender: mpsc::UnboundedSender<AsyncAdminObjectPickerRowsResult>,
    pub admin_picker_row_result_receiver: mpsc::UnboundedReceiver<AsyncAdminObjectPickerRowsResult>,
    pub schema_hydration_result_sender: mpsc::UnboundedSender<AsyncProfileSchemaHydrationResult>,
    pub schema_hydration_result_receiver:
        mpsc::UnboundedReceiver<AsyncProfileSchemaHydrationResult>,
    pub picker_catalog_result_sender: mpsc::UnboundedSender<AsyncPickerCatalogRefresh>,
    pub picker_catalog_result_receiver: mpsc::UnboundedReceiver<AsyncPickerCatalogRefresh>,
    pub pending_jobs: usize,
    pending_local_recompute: Option<PendingLocalRecompute>,
    pending_schema_profiles: HashSet<String>,
}

impl FormRuntime {
    pub fn new() -> Self {
        let (record_sender, record_receiver) = mpsc::unbounded_channel();
        let (currency_sender, currency_receiver) = mpsc::unbounded_channel();
        let (conversion_preview_sender, conversion_preview_receiver) = mpsc::unbounded_channel();
        let (company_sender, company_receiver) = mpsc::unbounded_channel();
        let (child_count_sender, child_count_receiver) = mpsc::unbounded_channel();
        let (link_projection_sender, link_projection_receiver) = mpsc::unbounded_channel();
        let (computed_result_sender, computed_result_receiver) = mpsc::unbounded_channel();
        let (picker_result_sender, picker_result_receiver) = mpsc::unbounded_channel();
        let (admin_picker_row_result_sender, admin_picker_row_result_receiver) =
            mpsc::unbounded_channel();
        let (schema_hydration_result_sender, schema_hydration_result_receiver) =
            mpsc::unbounded_channel();
        let (picker_catalog_result_sender, picker_catalog_result_receiver) =
            mpsc::unbounded_channel();
        Self {
            invalidated: HashSet::new(),
            record_sender,
            record_receiver,
            currency_sender,
            currency_receiver,
            conversion_preview_sender,
            conversion_preview_receiver,
            company_sender,
            company_receiver,
            child_count_sender,
            child_count_receiver,
            link_projection_sender,
            link_projection_receiver,
            computed_result_sender,
            computed_result_receiver,
            picker_result_sender,
            picker_result_receiver,
            admin_picker_row_result_sender,
            admin_picker_row_result_receiver,
            schema_hydration_result_sender,
            schema_hydration_result_receiver,
            picker_catalog_result_sender,
            picker_catalog_result_receiver,
            pending_jobs: 0,
            pending_local_recompute: None,
            pending_schema_profiles: HashSet::new(),
        }
    }

    pub fn begin_job(&mut self) {
        self.pending_jobs += 1;
    }

    pub fn finish_job(&mut self) {
        self.pending_jobs = self.pending_jobs.saturating_sub(1);
    }

    pub fn has_pending_work(&self) -> bool {
        self.pending_jobs > 0 || !self.invalidated.is_empty() || self.pending_local_recompute.is_some()
    }

    fn queue_local_recompute(
        &mut self,
        path: String,
        editor_instance: EditorInstanceId,
        form_state: FormState,
        version: u64,
        delay: Duration,
    ) {
        self.pending_local_recompute = Some(PendingLocalRecompute {
            path,
            editor_instance,
            version,
            form_state,
            ready_at: Instant::now() + delay,
        });
    }

    fn clear_pending_local_recompute(&mut self, editor_instance: &EditorInstanceId) -> bool {
        if self
            .pending_local_recompute
            .as_ref()
            .is_some_and(|pending| &pending.editor_instance == editor_instance)
        {
            self.pending_local_recompute = None;
            true
        } else {
            false
        }
    }

    fn take_pending_local_recompute(
        &mut self,
        editor_instance: &EditorInstanceId,
    ) -> Option<PendingLocalRecompute> {
        if self
            .pending_local_recompute
            .as_ref()
            .is_some_and(|pending| &pending.editor_instance == editor_instance)
        {
            self.pending_local_recompute.take()
        } else {
            None
        }
    }

    fn take_due_local_recompute(&mut self, now: Instant) -> Option<PendingLocalRecompute> {
        if self
            .pending_local_recompute
            .as_ref()
            .is_some_and(|pending| pending.ready_at <= now)
        {
            self.pending_local_recompute.take()
        } else {
            None
        }
    }

    fn begin_schema_hydration(&mut self, profile_name: &str) -> bool {
        self.pending_schema_profiles
            .insert(profile_name.to_string())
    }

    fn finish_schema_hydration(&mut self, profile_name: &str) {
        self.pending_schema_profiles.remove(profile_name);
        self.finish_job();
    }
}

impl Default for FormRuntime {
    fn default() -> Self {
        Self::new()
    }
}

pub async fn refresh_computed_form(
    grpc_client: &mut GrpcClient,
    editor: &mut tui_pages::canvas::FormEditor<FormState>,
    mark_unsaved: bool,
) -> Result<()> {
    if editor.data_provider().table_scripts.is_empty() {
        return Ok(());
    }

    editor
        .data_provider_mut()
        .invalidate_pending_computed_recompute();
    let mut candidate = editor.data_provider().clone();
    crate::pages::forms::scripts::refresh_script_fields(grpc_client, &mut candidate, mark_unsaved).await?;
    *editor.data_provider_mut() = candidate;
    apply_computed_field_registration(editor);
    Ok(())
}

pub fn schedule_full_computed_refresh(
    grpc_client: &GrpcClient,
    app_state: &mut AppState,
    path: &str,
) -> bool {
    // TODO(multiclient-computed-refresh): A future server row-change subscription should route a
    // matching displayed-row invalidation through this function. The event carries identity and
    // revision only; this path remains responsible for fresh SQLx hydration and Steel
    // evaluation. See server/docs/multiclient_computed_refresh.md.
    let editor_instance = app_state.editor_instance_for_path(path);
    schedule_full_computed_refresh_for_instance(grpc_client, app_state, &editor_instance)
}

pub fn schedule_full_computed_refresh_for_instance(
    grpc_client: &GrpcClient,
    app_state: &mut AppState,
    editor_instance: &EditorInstanceId,
) -> bool {
    schedule_full_computed_refresh_for_instance_with_revision(
        grpc_client,
        app_state,
        editor_instance,
        None,
    )
}

pub fn schedule_full_computed_refresh_for_instance_with_revision(
    grpc_client: &GrpcClient,
    app_state: &mut AppState,
    editor_instance: &EditorInstanceId,
    row_revision: Option<i64>,
) -> bool {
    let has_scripts = app_state
        .editor_for_instance_ref(editor_instance)
        .map(|editor| !editor.data_provider().table_scripts.is_empty())
        .unwrap_or(false);

    if !has_scripts {
        return false;
    }

    app_state
        .forms_runtime
        .clear_pending_local_recompute(editor_instance);

    let Some(editor) = app_state.editor_for_instance(editor_instance) else {
        return false;
    };

    let (version, snapshot) = {
        let form_state = editor.data_provider_mut();
        let version = form_state.next_computed_recompute_version();
        (version, form_state.clone())
    };

    let sender = app_state.forms_runtime.computed_result_sender.clone();
    let path = editor_instance.path().to_string();
    let editor_instance = editor_instance.clone();
    let grpc_client = grpc_client.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let mut update = compute_full_script_update(path, version, grpc_client, snapshot).await;
        update.editor_instance = editor_instance;
        if let Ok(application) = &mut update.outcome {
            application.row_revision = row_revision;
        }
        let _ = sender.send(update);
    });

    true
}

pub fn schedule_profile_schema_hydration(
    grpc_client: &GrpcClient,
    app_state: &mut AppState,
    profile_name: &str,
) -> bool {
    let Some(catalog) = app_state
        .table_catalog
        .as_ref()
        .filter(|catalog| catalog.scope.profile_name() == profile_name)
    else {
        return false;
    };

    let table_names = catalog
        .tables
        .iter()
        .map(|table| table.name.clone())
        .collect::<Vec<_>>();

    if table_names.is_empty() {
        return false;
    }

    let has_missing_schema = table_names.iter().any(|table_name| {
        let cache_key = format!("{}.{}", profile_name, table_name);
        !app_state.schema_cache.contains_key(&cache_key)
    });

    if !has_missing_schema {
        return false;
    }

    if !app_state.forms_runtime.begin_schema_hydration(profile_name) {
        return false;
    }

    let sender = app_state
        .forms_runtime
        .schema_hydration_result_sender
        .clone();
    let mut grpc_client = grpc_client.clone();
    let profile_name = profile_name.to_string();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let result = match grpc_client
            .get_table_structures(profile_name.clone(), table_names.clone())
            .await
        {
            Ok(response) => Ok(response),
            Err(batch_error) => {
                let mut table_structures = HashMap::new();
                let mut errors = Vec::new();

                for table_name in table_names {
                    match grpc_client
                        .get_table_structure(profile_name.clone(), table_name.clone())
                        .await
                    {
                        Ok(structure) => {
                            table_structures.insert(table_name, structure);
                        }
                        Err(error) => errors.push(format!("{}: {}", table_name, error)),
                    }
                }

                if table_structures.is_empty() {
                    Err(batch_error)
                } else {
                    if !errors.is_empty() {
                        tracing::warn!(
                            "Partially hydrated form picker schemas for profile '{}': {}",
                            profile_name,
                            errors.join("; ")
                        );
                    }
                    Ok(GetTableStructureResponse { table_structures })
                }
            }
        }
        .map_err(|error| error.to_string());

        let _ = sender.send(AsyncProfileSchemaHydrationResult {
            profile_name,
            result,
        });
    });

    true
}

pub fn schedule_debounced_local_recompute(
    app_state: &mut AppState,
    path: String,
    editor_instance: EditorInstanceId,
    form_state: FormState,
    version: u64,
) {
    app_state.forms_runtime.queue_local_recompute(
        path,
        editor_instance,
        form_state,
        version,
        LOCAL_RECOMPUTE_DEBOUNCE,
    );
}

pub fn schedule_local_recompute(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    path: String,
    editor_instance: EditorInstanceId,
    form_state: FormState,
    version: u64,
) {
    let sender = app_state.forms_runtime.computed_result_sender.clone();
    app_state.forms_runtime.begin_job();

    if script_edits_need_hydration(&form_state) {
        let grpc_client = grpc_client.clone();
        tokio::spawn(async move {
            let mut update = compute_full_script_update(path, version, grpc_client, form_state).await;
            update.editor_instance = editor_instance;
            // A stale result is dropped like any edit; the newer edit hydrates again.
            update.kind = ComputedFieldUpdateKind::Local;
            if let Ok(application) = &mut update.outcome {
                application.register_computed_fields = false;
            }
            let _ = sender.send(update);
        });
        return;
    }

    tokio::task::spawn_blocking(move || {
        let mut form_state = form_state;
        let (values, error) = collect_script_field_updates(&mut form_state);
        let outcome = match error {
            Some(error) => Err(error),
            None => Ok(ComputedFieldApplication {
                row_revision: None,
                value_overrides: form_state.value_overrides,
                hidden_script_values: form_state.hidden_script_values,
                linked_values: None,
                values,
                script_dependency_cache: None,
                register_computed_fields: false,
            }),
        };
        let _ = sender.send(AsyncComputedFieldUpdate {
            path,
            editor_instance,
            version,
            kind: ComputedFieldUpdateKind::Local,
            outcome,
        });
    });
}

pub fn flush_debounced_local_recompute(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    path: &str,
) -> bool {
    let editor_instance = app_state.editor_instance_for_path(path);
    let Some(pending) = app_state
        .forms_runtime
        .take_pending_local_recompute(&editor_instance)
    else {
        return false;
    };

    schedule_local_recompute(
        app_state,
        grpc_client,
        pending.path,
        pending.editor_instance,
        pending.form_state,
        pending.version,
    );
    true
}

pub fn clear_debounced_local_recompute(app_state: &mut AppState, path: &str) -> bool {
    let editor_instance = app_state.editor_instance_for_path(path);
    app_state
        .forms_runtime
        .clear_pending_local_recompute(&editor_instance)
}

fn flush_due_debounced_local_recompute(app_state: &mut AppState, grpc_client: &GrpcClient) -> bool {
    let Some(pending) = app_state
        .forms_runtime
        .take_due_local_recompute(Instant::now())
    else {
        return false;
    };

    schedule_local_recompute(
        app_state,
        grpc_client,
        pending.path,
        pending.editor_instance,
        pending.form_state,
        pending.version,
    );
    true
}

/// Keep the draft and its original revision for conflict detection. Clean
/// editors reload the full row, including copied values and accepted quotes.
/// The server does not name records that only read a changed value, and there is
/// no change subscription, so every other clean record of the profile reloads
/// quietly to refresh its LOOKUPs and live totals.
pub(crate) fn invalidate_records(
    app: &mut AppState,
    profile: &str,
    affected: Vec<common::proto::kompress::tables_data::AffectedRecord>,
    saved: Option<&EditorInstanceId>,
) {
    let revisions = affected.iter().map(|row| ((row.table_name.as_str(), row.id), row.row_revision))
        .collect::<HashMap<_, _>>();
    for (instance, editor) in &mut app.form_editor {
        if saved == Some(instance) { continue; }
        let form = editor.data_provider_mut();
        if form.is_search || (form.profile_name != profile && form.owner_profile != profile) { continue; }
        let Some(&revision) = revisions.get(&(form.table_name.as_str(), form.id)) else {
            if form.id > 0 && !form.has_unsaved_changes {
                app.forms_runtime.invalidated.insert(instance.clone());
            }
            continue;
        };
        if revision < form.row_revision { continue; }
        form.invalidate_pending_computed_recompute();
        form.bump_edit_version();
        form.change_review = None;
        form.reload_warning = Some(crate::tr!("record-changed"));
        if !form.has_unsaved_changes {
            app.forms_runtime.invalidated.insert(instance.clone());
        }
    }
}

fn reload_invalidated_records(app: &mut AppState, client: &GrpcClient, errors: &mut Vec<String>) -> bool {
    let mut redraw = false;
    for instance in std::mem::take(&mut app.forms_runtime.invalidated) {
        let Some(editor) = app.editor_for_instance_ref(&instance) else { continue };
        let form = editor.data_provider();
        if form.has_unsaved_changes || form.id <= 0 { continue; }
        let mut candidate = form.clone();
        let mut grpc = client.clone();
        let sender = app.forms_runtime.record_sender.clone();
        app.forms_runtime.begin_job();
        tokio::spawn(async move {
            let profile = candidate.profile_name.clone();
            let table = candidate.table_name.clone();
            let id = candidate.id;
            let edit_version = candidate.edit_version;
            let result = async {
                let row = grpc.get_table_data(profile.clone(), table.clone(), id).await
                    .map_err(|error| error.to_string())?;
                candidate.update_from_response(super::LoadedFormRecord::from_table_response(
                    row, candidate.current_position,
                ))?;
                super::logic::hydrate_link_display(&mut grpc, &mut candidate).await;
                candidate.queue_child_reference_counts();
                Ok(candidate)
            }.await;
            let _ = sender.send(RefreshedRecord { instance, profile, table, id, edit_version, result });
        });
        redraw = true;
    }
    while let Ok(update) = app.forms_runtime.record_receiver.try_recv() {
        app.forms_runtime.finish_job();
        let Some(editor) = app.editor_for_instance(&update.instance) else { continue };
        let form = editor.data_provider_mut();
        if form.has_unsaved_changes || form.edit_version != update.edit_version
            || form.profile_name != update.profile || form.table_name != update.table || form.id != update.id
        {
            continue;
        }
        match update.result {
            Ok(fresh) if fresh.row_revision >= form.row_revision => {
                *form = fresh;
                apply_computed_field_registration(editor);
            }
            Ok(_) => continue,
            Err(error) if form.reload_warning.is_none() => {
                tracing::debug!("Could not refresh {} #{}: {error}", form.table_name, form.id);
                continue;
            }
            Err(error) => errors.push(format!("{} #{} · {error}", form.table_name, form.id)),
        }
        redraw = true;
    }
    redraw
}

pub fn process_pending_updates(
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
) -> (bool, Vec<String>) {
    let _ = flush_due_debounced_local_recompute(app_state, grpc_client);
    let mut needs_redraw = super::companies::process(app_state, grpc_client);
    let mut errors = Vec::new();
    needs_redraw |= reload_invalidated_records(app_state, grpc_client, &mut errors);
    let mut hydration_retries = Vec::new();

    for (editor_instance, editor) in &mut app_state.form_editor {
        let form = editor.data_provider_mut();
        if form.is_search || !form.currency_sources_pending() { continue; }
        let mut snapshot = form.clone();
        for group in &form.money_groups {
            let Some(name) = FormState::currency_group_name(group) else { continue; };
            let Some(link) = &group.source_link else { continue; };
            if let Some(index) = form.fields.iter().position(|field| &field.data_key == link) {
                form.currency_source_links.insert(name.to_string(), form.values[index].clone());
            }
        }
        let editor_instance = editor_instance.clone();
        let edit_version = form.edit_version;
        let sender = app_state.forms_runtime.currency_sender.clone();
        let mut client = grpc_client.clone();
        app_state.forms_runtime.begin_job();
        tokio::spawn(async move {
            let before_values = snapshot.values.clone();
            let result = snapshot.follow_currency_sources(&mut client).await
                .map(|()| snapshot).map_err(|error| error.to_string());
            let _ = sender.send(AsyncCurrencySources { editor_instance, edit_version, before_values, result });
        });
    }
    let mut currency_refreshes = Vec::new();
    while let Ok(update) = app_state.forms_runtime.currency_receiver.try_recv() {
        app_state.forms_runtime.finish_job();
        let Some(editor) = app_state.editor_for_instance(&update.editor_instance) else { continue; };
        let form = editor.data_provider_mut();
        if form.edit_version != update.edit_version {
            form.currency_source_links.clear();
            continue;
        }
        match update.result {
            Ok(snapshot) => {
                let changed = update.before_values.iter().zip(&snapshot.values).enumerate()
                    .filter_map(|(index, (before, after))| (before != after).then_some(index)).collect::<Vec<_>>();
                for &index in &changed { form.values[index] = snapshot.values[index].clone(); }
                form.currency_source_links = snapshot.currency_source_links;
                form.paired_currencies = snapshot.paired_currencies;
                if !changed.is_empty() {
                    for index in changed { form.conversion_input_changed(index); }
                    form.bump_edit_version();
                    form.recompute_unsaved_changes();
                    form.conversion_preview_pending = true;
                    currency_refreshes.push(update.editor_instance);
                    needs_redraw = true;
                }
            }
            Err(error) => errors.push(error),
        }
    }
    for editor_instance in currency_refreshes {
        let _ = schedule_full_computed_refresh_for_instance(grpc_client, app_state, &editor_instance);
    }

    for (editor_instance, editor) in &mut app_state.form_editor {
        let form = editor.data_provider_mut();
        if !std::mem::take(&mut form.conversion_preview_pending) || form.is_search { continue; }
        form.rebuild_conversion_preview_display();
        needs_redraw = true;
        for conversion in &form.conversions {
            let Some(amount) = conversion.amount else { continue; };
            let Ok(Some(request)) = conversion.preview_request(form) else { continue; };
            if form.conversion_previews.get(&amount).is_some_and(|preview| preview.request == request && (preview.result.is_some() || (preview.error.is_none() && preview.edit_version == form.edit_version))) { continue; }
            form.conversion_previews.insert(amount, super::conversion_info::ConversionPreview {
                request: request.clone(), edit_version: form.edit_version, result: None, error: None,
            });
            let editor_instance = editor_instance.clone();
            let edit_version = form.edit_version;
            let sender = app_state.forms_runtime.conversion_preview_sender.clone();
            let mut client = grpc_client.clone();
            app_state.forms_runtime.begin_job();
            tokio::spawn(async move {
                let mut custom_rate_date = None;
                if let Some(selection) = &request.exchange_rate_selection {
                    if let Some(id) = selection.custom_rate_record_id {
                        let row = match selection.custom_rate_version {
                            Some(version) => client.get_table_data_version(request.profile_name.clone(), "custom_rates".into(), id, version).await,
                            None => client.get_table_data(request.profile_name.clone(), "custom_rates".into(), id).await,
                        };
                        custom_rate_date = row.ok().and_then(|row| row.data.get("rate_date").cloned()).map(|date| (id, date));
                    }
                }
                let result = client.preview_direct_conversion(request.clone()).await.map_err(|error| error.to_string());
                let _ = sender.send(AsyncConversionPreview { editor_instance, edit_version, amount, request, result, custom_rate_date });
            });
        }
    }
    while let Ok(update) = app_state.forms_runtime.conversion_preview_receiver.try_recv() {
        app_state.forms_runtime.finish_job();
        let Some(editor) = app_state.editor_for_instance(&update.editor_instance) else { continue; };
        let form = editor.data_provider_mut();
        if form.edit_version != update.edit_version { continue; }
        let Some(conversion) = form.conversions.iter().find(|conversion| conversion.amount == Some(update.amount)).cloned() else { continue; };
        if form.proof_id(&conversion).is_some() { continue; }
        if conversion.preview_request(form).ok().flatten().as_ref() != Some(&update.request) { continue; }
        if !form.conversion_previews.get(&update.amount).is_some_and(|preview| preview.request == update.request) { continue; }
        if let Some((id, date)) = update.custom_rate_date {
            form.custom_rate_dates.insert(id, date);
            let before = form.values.clone();
            form.clear_mismatched_rate(&conversion);
            if form.values != before {
                form.conversion_previews.clear();
                form.bump_edit_version();
                form.recompute_unsaved_changes();
                form.conversion_preview_pending = true;
                form.rebuild_conversion_preview_display();
                needs_redraw = true;
                continue;
            }
        }
        if let Some(preview) = form.conversion_previews.get_mut(&update.amount) {
            match update.result {
                Ok(result) => { preview.result = Some(result); preview.error = None; }
                Err(error) => { preview.result = None; preview.error = Some(error); }
            }
        }
        form.rebuild_conversion_preview_display();
        needs_redraw = true;
    }

    for (editor_instance, editor) in &mut app_state.form_editor {
        let state = editor.data_provider_mut();
        if !std::mem::take(&mut state.child_counts_pending) {
            continue;
        }
        let Some(request) = state.child_count_request.clone() else {
            continue;
        };
        let row_id = state.id;
        let profile = state.child_reference_profile.clone();
        let references = state.child_references.values().cloned().collect::<Vec<_>>();
        let editor_instance = editor_instance.clone();
        let sender = app_state.forms_runtime.child_count_sender.clone();
        let mut client = grpc_client.clone();
        app_state.forms_runtime.begin_job();
        tokio::spawn(async move {
            let counts = client
                .count_table_rows_batch(
                    profile,
                    references
                        .iter()
                        .map(|reference| {
                            (
                                reference.child_table.clone(),
                                reference.foreign_key.clone(),
                                row_id.to_string(),
                            )
                        })
                        .collect(),
                )
                .await;
            let counts = references
                .into_iter()
                .zip(counts)
                .map(|(reference, count)| (reference.field_index, count))
                .collect();
            let _ = sender.send(AsyncChildCounts {
                editor_instance,
                request,
                row_id,
                counts,
            });
        });
    }

    // A link changed by any path loads its projected values in the background; the
    // form stays usable and the values are filled in when they arrive.
    let mut projection_refreshes = Vec::new();
    for (editor_instance, editor) in &mut app_state.form_editor {
        let state = editor.data_provider_mut();
        let (loads, cleared) = state.begin_link_projection_loads();
        if cleared {
            projection_refreshes.push(editor_instance.clone());
            needs_redraw = true;
        }
        for load in loads {
            let profile_name = state.profile_name.clone();
            let editor_instance = editor_instance.clone();
            let sender = app_state.forms_runtime.link_projection_sender.clone();
            let mut client = grpc_client.clone();
            app_state.forms_runtime.begin_job();
            tokio::spawn(async move {
                let data = client
                    .get_table_data_version(profile_name, load.table_name, load.id, 0)
                    .await
                    .map(|response| response.data)
                    .map_err(|error| error.to_string());
                let _ = sender.send(AsyncLinkProjection {
                    editor_instance,
                    field_index: load.field_index,
                    id: load.id,
                    data,
                });
            });
        }
    }

    while let Ok(update) = app_state.forms_runtime.link_projection_receiver.try_recv() {
        app_state.forms_runtime.finish_job();
        let Some(editor) = app_state.editor_for_instance(&update.editor_instance) else {
            continue;
        };
        let data = update
            .data
            .map_err(|error| {
                tracing::warn!("Could not load linked values for id {}: {error}", update.id);
            })
            .ok();
        if editor
            .data_provider_mut()
            .finish_link_projection_load(update.field_index, update.id, data.as_ref())
        {
            if !projection_refreshes.contains(&update.editor_instance) {
                projection_refreshes.push(update.editor_instance);
            }
            needs_redraw = true;
        }
    }

    for editor_instance in projection_refreshes {
        let _ =
            schedule_full_computed_refresh_for_instance(grpc_client, app_state, &editor_instance);
    }

    while let Ok(update) = app_state.forms_runtime.child_count_receiver.try_recv() {
        app_state.forms_runtime.finish_job();
        if let Some(editor) = app_state.editor_for_instance(&update.editor_instance) {
            needs_redraw |= editor.data_provider_mut().apply_child_reference_counts(
                &update.request,
                update.row_id,
                update.counts,
            );
        }
    }

    while let Ok(update) = app_state
        .forms_runtime
        .schema_hydration_result_receiver
        .try_recv()
    {
        app_state
            .forms_runtime
            .finish_schema_hydration(&update.profile_name);

        match update.result {
            Ok(response) => {
                for (table_name, structure) in response.table_structures {
                    let cache_key = format!("{}.{}", update.profile_name, table_name);
                    app_state
                        .schema_cache
                        .insert(cache_key, std::sync::Arc::new(structure));
                }
                needs_redraw = true;
            }
            Err(error) => {
                tracing::warn!(
                    "Failed to hydrate form picker schemas for profile '{}': {}",
                    update.profile_name,
                    error
                );
            }
        }
    }

    while let Ok(update) = app_state.forms_runtime.computed_result_receiver.try_recv() {
        app_state.forms_runtime.finish_job();

        let Some(editor) = app_state.editor_for_instance(&update.editor_instance) else {
            continue;
        };

        let form_state = editor.data_provider_mut();
        if update.version != form_state.computed_recompute_version {
            if update.kind == ComputedFieldUpdateKind::Hydrated {
                hydration_retries.push(update.editor_instance);
            }
            continue;
        }

        match update.outcome {
            Ok(application) => {
                form_state.value_overrides = application.value_overrides;
                form_state.hidden_script_values = application.hidden_script_values;
                if let Some(row_revision) = application.row_revision {
                    form_state.row_revision = row_revision;
                }
                if let Some(script_dependency_cache) = application.script_dependency_cache {
                    form_state.script_dependency_cache = script_dependency_cache;
                }
                for (index, value) in application.values {
                    let changed = form_state.values.get(index) != Some(&value);
                    form_state.set_field_value_with_mode(index, value, false);
                    if changed {
                        form_state.conversion_input_changed(index);
                        form_state.conversion_preview_pending = true;
                    }
                }
                if let Some(values) = application.linked_values {
                    form_state.apply_saved_linked_values(values);
                }
                if application.register_computed_fields {
                    apply_computed_field_registration(editor);
                }
            }
            Err(error) => {
                tracing::error!(
                    "Computed script refresh failed for '{}': {}",
                    update.path,
                    error
                );
                errors.push(format!("{}: {}", update.path, error));
                app_state.interaction.command_message = crate::tr!(
                    "status-computed-refresh-failed",
                    "error" => error
                );
            }
        }

        needs_redraw = true;
    }

    for editor_instance in hydration_retries {
        let _ =
            schedule_full_computed_refresh_for_instance(grpc_client, app_state, &editor_instance);
    }

    (needs_redraw, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_form_state() -> FormState {
        FormState::new("profile".into(), "table".into(), Vec::new())
    }

    #[test]
    fn pending_local_recompute_counts_as_pending_work() {
        let mut runtime = FormRuntime::new();
        assert!(!runtime.has_pending_work());

        runtime.queue_local_recompute(
            "profile/table".into(),
            EditorInstanceId::canonical("profile/table"),
            empty_form_state(),
            1,
            Duration::ZERO,
        );

        assert!(runtime.has_pending_work());
    }

    #[test]
    fn due_local_recompute_can_be_taken() {
        let mut runtime = FormRuntime::new();
        runtime.queue_local_recompute(
            "profile/table".into(),
            EditorInstanceId::canonical("profile/table"),
            empty_form_state(),
            7,
            Duration::ZERO,
        );

        let pending = runtime.take_due_local_recompute(Instant::now());

        assert!(pending.is_some());
        assert!(!runtime.has_pending_work());
    }

    #[test]
    fn clear_pending_local_recompute_is_path_specific() {
        let mut runtime = FormRuntime::new();
        runtime.queue_local_recompute(
            "profile/table".into(),
            EditorInstanceId::canonical("profile/table"),
            empty_form_state(),
            3,
            Duration::ZERO,
        );

        assert!(
            !runtime.clear_pending_local_recompute(&EditorInstanceId::canonical("other/table"))
        );
        assert!(runtime.has_pending_work());
        assert!(
            runtime.clear_pending_local_recompute(&EditorInstanceId::canonical("profile/table"))
        );
        assert!(!runtime.has_pending_work());
    }
}
