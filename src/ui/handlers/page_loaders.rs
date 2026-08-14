use crate::buffer::state::{AppView, BufferState};
use crate::config::binds::config::Config;
use crate::dialog::{hide_dialog, show_dialog, show_loading_dialog, update_dialog};
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::navigation::{NavigationCoordinator, NavigationEvent, Page, Router};
use crate::pages::admin::admin::loader;
use crate::pages::forms;
use crate::services::grpc_client::GrpcClient;
use crate::services::ui_service::UiService;
use crate::state::app::state::AppState;
use crate::ui::handlers::context::DialogPurpose;
use anyhow::Result;
use tracing::error;

pub struct PageLoaderOutcome {
    pub needs_redraw: bool,
    pub table_just_switched: bool,
    pub position_changed: bool,
}

#[allow(clippy::too_many_arguments)]
pub async fn process_page_loaders(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    config: &Config,
    orchestrator: &mut ClientFocusManager,
    router: &mut Router,
    buffer_state: &mut BufferState,
    prev_view_profile_name: &mut Option<String>,
    prev_view_table_name: &mut Option<String>,
    position_before_event: u64,
) -> Result<PageLoaderOutcome> {
    let mut needs_redraw = false;
    let mut table_just_switched = false;

    needs_redraw |=
        forms::loader::process_pending_form_updates(grpc_client, app_state, router, orchestrator);

    if let Page::Form(_) = &router.current {
        let (switched, redraw) = handle_table_switch(
            grpc_client,
            app_state,
            config,
            orchestrator,
            prev_view_profile_name,
            prev_view_table_name,
        )
        .await;
        table_just_switched = switched;
        needs_redraw |= redraw;
    }

    if let Some(AppView::Admin) = buffer_state.get_active_view() {
        needs_redraw |=
            refresh_admin_page(grpc_client, app_state, orchestrator, router, buffer_state).await;
    }

    if let Some(AppView::NonAdmin) = buffer_state.get_active_view() {
        needs_redraw |=
            refresh_non_admin_page(grpc_client, app_state, orchestrator, router, buffer_state)
                .await;
    }

    {
        let mut command_message = std::mem::take(&mut app_state.interaction.command_message);
        needs_redraw |= crate::pages::add_logic::loader::process_pending_table_structure_fetch(
            app_state,
            router,
            grpc_client,
            &mut command_message,
        )
        .await
        .unwrap_or(false);
        needs_redraw |= crate::pages::add_validation::loader::process_pending_validation_fetch(
            app_state,
            router,
            grpc_client,
            &mut command_message,
        )
        .await
        .unwrap_or(false);
        needs_redraw |=
            crate::pages::import_export::export::loader::process_pending_export_preview_fetch(
                app_state,
                router,
                grpc_client,
                &mut command_message,
            )
            .await
            .unwrap_or(false);
        needs_redraw |=
            crate::pages::add_validation::loader::refresh_active_validation_page_context(
                router,
                orchestrator,
                grpc_client,
                &mut command_message,
            )
            .await
            .unwrap_or(false);
        needs_redraw |=
            crate::pages::add_validation_set::loader::refresh_active_validation_set_rules(
                app_state,
                orchestrator,
                router,
                grpc_client,
                &mut command_message,
            )
            .await
            .unwrap_or(false);
        needs_redraw |= crate::pages::add_table::loader::refresh_active_add_table_relations(
            grpc_client,
            app_state,
            router,
            &mut command_message,
        )
        .await
        .unwrap_or(false);
        app_state.interaction.command_message = command_message;
    }

    if let Page::AddLogic(state) = &mut router.current {
        needs_redraw |= crate::pages::add_logic::loader::maybe_fetch_columns_for_awaiting_table(
            grpc_client,
            state,
            &mut app_state.interaction.command_message,
        )
        .await
        .unwrap_or(false);
    }

    let current_position = get_current_position(router, app_state);
    let position_changed = current_position != position_before_event;

    if let Page::Form(path) = &router.current {
        needs_redraw |=
            forms::loader::apply_pending_picker_selection(grpc_client, app_state, path).await;

        let has_unsaved_changes = app_state
            .form_state_for_path_ref(path)
            .is_some_and(|form| form.has_unsaved_changes());
        let should_refresh_ledger_preview = table_just_switched
            || (position_changed
                && !has_unsaved_changes
                && !app_state.is_canvas_edit_mode_at(path));
        if !table_just_switched
            && position_changed
            && !has_unsaved_changes
            && !app_state.is_canvas_edit_mode_at(path)
        {
            tracing::info!(
                target: "form_entry_navigation",
                "position change detected: path={} before={} after={}",
                path,
                position_before_event,
                current_position
            );
            let mut command_message = std::mem::take(&mut app_state.interaction.command_message);
            needs_redraw |=
                handle_position_change(grpc_client, app_state, path, &mut command_message).await;
            app_state.interaction.command_message = command_message;
        }

        if should_refresh_ledger_preview
            && let Some(form) = app_state.form_state_for_path_ref(path)
        {
            if let Some(journal_id) = form.journal_id {
                let key = crate::pages::ledger::LedgerKey::new(
                    form.profile_name.clone(),
                    journal_id,
                );
                app_state.ledger_views.remove(&key);
                app_state.pending_ledger_preview = Some(key);
            } else {
                needs_redraw |= buffer_state.close_ledger_preview();
            }
        }
    }

    if let Some(key) = app_state.pending_ledger_preview.take() {
        needs_redraw |= buffer_state.ensure_ledger_preview(&key.profile_name, key.journal_id);
    }
    needs_redraw |= sync_ledger_previews(grpc_client, app_state, buffer_state).await;

    Ok(PageLoaderOutcome {
        needs_redraw,
        table_just_switched,
        position_changed,
    })
}

async fn sync_ledger_previews(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    buffer_state: &BufferState,
) -> bool {
    let ledger_keys = buffer_state
        .workspace
        .panes
        .iter()
        .filter_map(|pane| match &pane.view {
            AppView::Ledger {
                profile_name,
                journal_id,
            } if *journal_id > 0 => Some(crate::pages::ledger::LedgerKey::new(
                profile_name.clone(),
                *journal_id,
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut changed = false;

    for key in ledger_keys {
        if app_state.ledger_views.contains_key(&key) {
            continue;
        }
        let state = match grpc_client
            .get_journal(key.profile_name.clone(), key.journal_id)
            .await
        {
            Ok(journal) => crate::pages::ledger::LedgerViewState::Loaded(journal),
            Err(error) => crate::pages::ledger::LedgerViewState::Error(format!(
                "Failed to load ledger #{}: {:#}",
                key.journal_id, error
            )),
        };
        app_state.ledger_views.insert(key, state);
        changed = true;
    }

    changed
}

fn get_current_position(router: &Router, app_state: &mut AppState) -> u64 {
    if let Page::Form(path) = &router.current {
        app_state
            .form_state_for_path(path)
            .map(|fs| fs.current_position)
            .unwrap_or(1)
    } else {
        1
    }
}

async fn refresh_admin_page(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    router: &mut Router,
    buffer_state: &mut BufferState,
) -> bool {
    if let Page::Admin(admin_state) = &mut router.current {
        if let Err(e) = loader::refresh_admin_state(grpc_client, app_state, admin_state).await {
            error!("Failed to refresh admin state: {}", e);
            let message = format!("Error refreshing admin data: {:#}", e);
            if app_state.interaction.command_message != message {
                show_dialog(
                    orchestrator,
                    &crate::tr!("dialog-server-error-title"),
                    &message,
                    vec![crate::tr!("common-ok")],
                    DialogPurpose::ServerRequestFailed,
                );
            }
            app_state.interaction.command_message = message;
            return true;
        }
        false
    } else {
        navigate_to_view(AppView::Admin, orchestrator, router, buffer_state)
    }
}

async fn refresh_non_admin_page(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    router: &mut Router,
    buffer_state: &mut BufferState,
) -> bool {
    if let Page::NonAdmin(non_admin_state) = &mut router.current {
        if let Err(e) = crate::pages::admin::main::loader::refresh_non_admin_state(
            grpc_client,
            app_state,
            non_admin_state,
        )
        .await
        {
            error!("Failed to refresh non-admin state: {}", e);
            let message = format!("Error refreshing non-admin data: {:#}", e);
            if app_state.interaction.command_message != message {
                show_dialog(
                    orchestrator,
                    &crate::tr!("dialog-server-error-title"),
                    &message,
                    vec![crate::tr!("common-ok")],
                    DialogPurpose::ServerRequestFailed,
                );
            }
            app_state.interaction.command_message = message;
            return true;
        }
        false
    } else {
        navigate_to_view(AppView::NonAdmin, orchestrator, router, buffer_state)
    }
}

fn navigate_to_view(
    view: AppView,
    orchestrator: &mut ClientFocusManager,
    router: &mut Router,
    buffer_state: &mut BufferState,
) -> bool {
    let (_, focus_intent) =
        NavigationCoordinator::navigate(NavigationEvent::NavigateTo(view), router, buffer_state);
    if let Some(intent) = focus_intent {
        orchestrator.apply_client_focus_intent(intent);
    }
    true
}

async fn handle_table_switch(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    config: &Config,
    orchestrator: &mut ClientFocusManager,
    prev_profile: &mut Option<String>,
    prev_table: &mut Option<String>,
) -> (bool, bool) {
    let current_profile = app_state.current_view_profile_name.clone();
    let current_table = app_state.current_view_table_name.clone();

    if *prev_profile == current_profile && *prev_table == current_table {
        return (false, false);
    }

    let (Some(prof_name), Some(tbl_name)) = (current_profile.as_ref(), current_table.as_ref())
    else {
        return (false, false);
    };

    show_loading_dialog(
        orchestrator,
        &crate::tr!("loading-table-title"),
        &crate::tr!("status-loading-table", "profile" => prof_name.to_string(), "table" => tbl_name.to_string()),
    );

    match forms::loader::ensure_form_loaded_and_count(
        grpc_client,
        app_state,
        config,
        orchestrator,
        prof_name,
        tbl_name,
    )
    .await
    {
        Ok(()) => {
            hide_dialog(orchestrator);
            *prev_profile = current_profile;
            *prev_table = current_table;

            (true, true)
        }
        Err(e) => {
            update_dialog(
                orchestrator,
                &crate::tr!("status-error-loading-table", "error" => format!("{}", e)),
                vec![crate::tr!("common-ok")],
                DialogPurpose::LoginFailed,
            );
            app_state.current_view_profile_name = prev_profile.clone();
            app_state.current_view_table_name = prev_table.clone();
            (false, true)
        }
    }
}

async fn handle_position_change(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    path: &str,
    command_message: &mut String,
) -> bool {
    {
        let Some(editor) = app_state.editor_for_path(path) else {
            return false;
        };

        let form_state = editor.data_provider_mut();
        if form_state.current_position > form_state.total_count {
            tracing::info!(
                target: "form_entry_navigation",
                "switching to new-entry view: path={} current_position={} total_count={}",
                path,
                form_state.current_position,
                form_state.total_count
            );
            form_state.reset_to_empty();
            form_state.apply_filter_locked_values();
            *command_message = crate::tr!(
                "status-new-entry",
                "profile" => form_state.profile_name.to_string(),
                "table" => form_state.table_name.to_string()
            );
        } else {
            tracing::info!(
                target: "form_entry_navigation",
                "loading existing entry: path={} current_position={} total_count={}",
                path,
                form_state.current_position,
                form_state.total_count
            );
            match UiService::load_table_data_by_position(grpc_client, form_state).await {
                Ok(load_message) => {
                    if command_message.is_empty() || !load_message.starts_with("Error") {
                        *command_message = load_message;
                    }
                }
                Err(e) => {
                    *command_message =
                        crate::tr!("status-error-loading-data", "error" => format!("{}", e));
                }
            }
        }
    }

    if app_state.apply_form_draft_for_current_row(path) {
        tracing::info!(
            target: "form_entry_navigation",
            "restored unsaved draft for path={}",
            path
        );
    }
    let _ = forms::runtime::schedule_full_computed_refresh(grpc_client, app_state, path);

    true
}
