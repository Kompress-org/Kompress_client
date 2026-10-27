use crate::buffer::state::{AppView, BufferState, PaneEditors};
use crate::config::binds::config::Config;
use crate::dialog::{hide_dialog, show_dialog, show_loading_dialog, update_dialog};
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::navigation::{NavigationCoordinator, NavigationEvent, Page, Router};
use crate::pages::admin::admin::loader;
use crate::pages::admin::main::state::NonAdminRefresh;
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
    pane_editors: &mut PaneEditors,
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

    if let Page::Form(path) = &router.current {
        match forms::loader::refresh_selected_profile_references(
            grpc_client,
            app_state,
            orchestrator,
            path,
        )
        .await
        {
            Ok(refreshed) => needs_redraw |= refreshed,
            Err(error) => {
                app_state.interaction.command_message = format!("{error:#}");
                needs_redraw = true;
            }
        }
    }

    if let Some(AppView::Admin) = buffer_state.get_active_view() {
        needs_redraw |= refresh_admin_page(
            grpc_client,
            app_state,
            orchestrator,
            router,
            buffer_state,
            pane_editors,
        )
        .await;
    }

    if let Some(AppView::NonAdmin) = buffer_state.get_active_view() {
        needs_redraw |= refresh_non_admin_page(
            grpc_client,
            app_state,
            orchestrator,
            router,
            buffer_state,
            pane_editors,
        )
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
    let mut preview_source_focused = false;

    if let Page::Form(path) = &router.current {
        needs_redraw |=
            forms::loader::apply_pending_picker_selection(grpc_client, app_state, path).await;

        let (has_unsaved_changes, position_needs_load) = app_state
            .form_state_for_path_ref(path)
            .map(|form| {
                (
                    form.has_unsaved_changes(),
                    form.current_position != form.loaded_position,
                )
            })
            .unwrap_or((false, false));
        if !table_just_switched
            && position_changed
            && position_needs_load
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
            needs_redraw |= handle_position_change(
                grpc_client,
                app_state,
                path,
                position_before_event,
                &mut command_message,
            )
            .await;
            app_state.interaction.command_message = command_message;
        }

        let form_is_focused = crate::buffer::active_pane_view(buffer_state)
            .and_then(AppView::form_path)
            .is_some_and(|active_path| active_path == path);
        if form_is_focused && let Some(form) = app_state.form_state_for_path_ref(path) {
            let source = crate::pages::preview::PreviewSource::from_form(form);
            // A kind the user asked for by hand outranks the automatic one, and
            // is resolved against the row the form is on now.
            let target = app_state
                .preview
                .pinned_kind()
                .and_then(|kind| crate::pages::preview::resolve_form(kind, form))
                .or_else(|| crate::pages::preview::resolve_automatic_form(config, form));
            if target.is_some() {
                preview_source_focused = true;
                app_state.preview.request_row_target(source, target);
            }
        }
    }

    if !preview_source_focused {
        app_state.preview.suspend();
    }

    let active_view_before_preview = crate::buffer::active_pane_view(buffer_state).cloned();
    let preview_changed = app_state.preview.apply_pending(buffer_state, pane_editors);
    needs_redraw |= preview_changed;
    let active_view_after_preview = crate::buffer::active_pane_view(buffer_state).cloned();
    if preview_changed
        && active_view_before_preview != active_view_after_preview
        && let Some(view) = active_view_after_preview
    {
        navigate_to_view(
            view,
            orchestrator,
            router,
            buffer_state,
            pane_editors,
            app_state,
        );
        app_state.set_active_editor_instance(pane_editors.active(buffer_state).cloned());
    }
    // Fetch visible previews after the panes have settled, so a preview opened
    // this frame is filled this frame.
    needs_redraw |= app_state
        .preview
        .sync_visible(grpc_client, buffer_state)
        .await;

    needs_redraw |=
        crate::pages::accounting::picker::load_preview(app_state, grpc_client, orchestrator).await;

    Ok(PageLoaderOutcome {
        needs_redraw,
        table_just_switched,
        position_changed,
    })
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
    pane_editors: &mut PaneEditors,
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
        navigate_to_view(
            AppView::Admin,
            orchestrator,
            router,
            buffer_state,
            pane_editors,
            app_state,
        )
    }
}

async fn refresh_non_admin_page(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    router: &mut Router,
    buffer_state: &mut BufferState,
    pane_editors: &mut PaneEditors,
) -> bool {
    if let Page::NonAdmin(non_admin_state) = &mut router.current {
        if non_admin_state.refresh == NonAdminRefresh::Attempted {
            return false;
        }
        non_admin_state.refresh = NonAdminRefresh::Attempted;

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
        true
    } else {
        navigate_to_view(
            AppView::NonAdmin,
            orchestrator,
            router,
            buffer_state,
            pane_editors,
            app_state,
        )
    }
}

fn navigate_to_view(
    view: AppView,
    orchestrator: &mut ClientFocusManager,
    router: &mut Router,
    buffer_state: &mut BufferState,
    pane_editors: &mut PaneEditors,
    app_state: &AppState,
) -> bool {
    let (_, focus_intent) = NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(view),
        router,
        buffer_state,
        pane_editors,
        app_state,
    );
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
            let reason = e
                .chain()
                .rev()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(": ");
            update_dialog(
                orchestrator,
                &crate::tr!("status-error-loading-table", "error" => reason),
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
    previous_position: u64,
    command_message: &mut String,
) -> bool {
    let destination_loaded = {
        let Some(editor) = app_state.editor_for_path(path) else {
            return false;
        };

        let form_state = editor.data_provider_mut();
        if form_state.active_filter.is_some()
            && form_state.current_position > form_state.total_count
        {
            tracing::info!(
                target: "form_entry_navigation",
                "switching to new-entry view: path={} current_position={} total_count={}",
                path,
                form_state.current_position,
                form_state.total_count
            );
            form_state.begin_new_row();
            *command_message = crate::tr!(
                "status-new-entry",
                "profile" => form_state.profile_name.to_string(),
                "table" => form_state.table_name.to_string()
            );
            true
        } else {
            tracing::info!(
                target: "form_entry_navigation",
                "loading existing entry: path={} current_position={} total_count={}",
                path,
                form_state.current_position,
                form_state.total_count
            );
            let load_result = if form_state.active_filter.is_some() {
                UiService::load_table_data_by_position(grpc_client, form_state).await
            } else {
                let delta = if form_state.id == 0 {
                    -1
                } else if form_state.current_position < previous_position {
                    -1
                } else {
                    1
                };
                UiService::load_adjacent_table_data(grpc_client, form_state, delta).await
            };
            match load_result {
                Ok(load_message) => {
                    if command_message.is_empty() || !load_message.starts_with("Error") {
                        *command_message = load_message;
                    }
                    true
                }
                Err(e) => {
                    *command_message =
                        crate::tr!("status-error-loading-data", "error" => format!("{}", e));
                    false
                }
            }
        }
    };

    if app_state.apply_form_draft_for_current_row(path) {
        tracing::info!(
            target: "form_entry_navigation",
            "restored unsaved draft for path={}",
            path
        );
    }
    if destination_loaded {
        crate::pages::forms::cursor::apply_navigation_cursor(app_state, path);
    }
    let _ = forms::runtime::schedule_full_computed_refresh(grpc_client, app_state, path);

    true
}
