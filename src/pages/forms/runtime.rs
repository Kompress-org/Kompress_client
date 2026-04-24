use crate::pages::forms::scripts::{
    apply_computed_field_registration, compute_full_script_update, compute_script_field_updates,
};
use crate::pages::forms::FormState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::Result;
use std::collections::HashMap;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub struct AsyncComputedFieldUpdate {
    pub path: String,
    pub version: u64,
    pub values: Vec<(usize, String)>,
    pub related_row_cache: Option<HashMap<String, HashMap<String, String>>>,
    pub table_column_types: Option<HashMap<String, HashMap<String, String>>>,
    pub register_computed_fields: bool,
}

pub struct FormRuntime {
    pub computed_result_sender: mpsc::UnboundedSender<AsyncComputedFieldUpdate>,
    pub computed_result_receiver: mpsc::UnboundedReceiver<AsyncComputedFieldUpdate>,
    pub pending_jobs: usize,
}

impl FormRuntime {
    pub fn new() -> Self {
        let (computed_result_sender, computed_result_receiver) = mpsc::unbounded_channel();
        Self {
            computed_result_sender,
            computed_result_receiver,
            pending_jobs: 0,
        }
    }

    pub fn begin_job(&mut self) {
        self.pending_jobs += 1;
    }

    pub fn finish_job(&mut self) {
        self.pending_jobs = self.pending_jobs.saturating_sub(1);
    }

    pub fn has_pending_work(&self) -> bool {
        self.pending_jobs > 0
    }
}

impl Default for FormRuntime {
    fn default() -> Self {
        Self::new()
    }
}

pub async fn refresh_computed_form(
    grpc_client: &mut GrpcClient,
    editor: &mut canvas::FormEditor<FormState>,
    mark_unsaved: bool,
) -> Result<()> {
    if editor.data_provider().table_scripts.is_empty() {
        return Ok(());
    }

    editor
        .data_provider_mut()
        .invalidate_pending_computed_recompute();
    crate::pages::forms::scripts::refresh_script_context(grpc_client, editor.data_provider_mut())
        .await?;
    crate::pages::forms::scripts::recompute_script_fields(editor.data_provider_mut(), mark_unsaved);
    apply_computed_field_registration(editor);
    Ok(())
}

pub fn schedule_full_computed_refresh(
    grpc_client: &GrpcClient,
    app_state: &mut AppState,
    path: &str,
) -> bool {
    let Some(editor) = app_state.editor_for_path(path) else {
        return false;
    };

    if editor.data_provider().table_scripts.is_empty() {
        return false;
    }

    let (version, snapshot) = {
        let form_state = editor.data_provider_mut();
        let version = form_state.next_computed_recompute_version();
        (version, form_state.clone())
    };

    let sender = app_state.forms_runtime.computed_result_sender.clone();
    let path = path.to_string();
    let grpc_client = grpc_client.clone();
    app_state.forms_runtime.begin_job();

    tokio::spawn(async move {
        let update = compute_full_script_update(path, version, grpc_client, snapshot).await;
        let _ = sender.send(update);
    });

    true
}

pub fn schedule_local_recompute(
    app_state: &mut AppState,
    path: String,
    form_state: FormState,
    version: u64,
) {
    let sender = app_state.forms_runtime.computed_result_sender.clone();
    app_state.forms_runtime.begin_job();

    tokio::task::spawn_blocking(move || {
        let values = compute_script_field_updates(form_state);
        let _ = sender.send(AsyncComputedFieldUpdate {
            path,
            version,
            values,
            related_row_cache: None,
            table_column_types: None,
            register_computed_fields: false,
        });
    });
}

pub fn process_pending_updates(app_state: &mut AppState) -> bool {
    let mut needs_redraw = false;

    while let Ok(update) = app_state.forms_runtime.computed_result_receiver.try_recv() {
        app_state.forms_runtime.finish_job();

        let Some(editor) = app_state.editor_for_path(&update.path) else {
            continue;
        };

        let form_state = editor.data_provider_mut();
        if update.version != form_state.computed_recompute_version {
            continue;
        }

        if let Some(related_row_cache) = update.related_row_cache {
            form_state.related_row_cache = related_row_cache;
        }

        if let Some(table_column_types) = update.table_column_types {
            form_state.table_column_types = table_column_types;
        }

        for (index, value) in update.values {
            form_state.set_field_value_with_mode(index, value, false);
        }

        if update.register_computed_fields {
            apply_computed_field_registration(editor);
        }

        needs_redraw = true;
    }

    needs_redraw
}
