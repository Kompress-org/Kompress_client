// src/ui/handlers/ui.rs

use crate::buffer::state::AppView;
use crate::buffer::state::BufferState;
use crate::config::binds::config::Config;
use crate::config::storage::storage::load_auth_data;
use crate::editor_instance::EditorInstanceId;
use crate::executor::canvas_widgets::ActiveCanvasWidgets;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt, FocusTarget};
use crate::modes::handlers::event::{ClientTuiState, EventHandler};
use crate::navigation::{NavigationCoordinator, NavigationEvent};
use crate::navigation::{Page, Router};
use crate::pages::import_export::import::logic::ImportResult;
use crate::pages::login::LoginResult;
use crate::pages::register::RegisterResult;
use crate::services::grpc_client::GrpcClient;
use crate::services::ui_service::UiService;
use crate::state::app::state::AppState;
use crate::state::pages::auth::UserRole;
use crate::state::pages::auth::normalize_view_for_role;
use crate::tui::terminal::TerminalCore;
use crate::ui::handlers::async_results::{
    process_form_save_result, process_import_result, process_login_result, process_register_result,
    process_save_logic_result, process_save_table_result, process_save_validation_result,
};
use crate::ui::handlers::autocomplete::{
    process_autocomplete_results, schedule_form_reference_suggestions,
};
use crate::ui::handlers::overlay_paste::handle_manual_overlay_paste;
use crate::ui::handlers::page_loaders::process_page_loaders;
use crate::ui::handlers::render::render_ui;
use anyhow::{Context, Result};
use crossterm::event as crossterm_event;
use std::time::Instant;
use tokio::sync::mpsc;
use tracing::{error, info};
use tui_pages::canvas::{AppMode, DefaultCursorBehavior, update_default_cursor_style};

#[cfg(feature = "ui-debug")]
use crate::state::app::state::DebugState;
#[cfg(feature = "ui-debug")]
use crate::utils::debug_logger::pop_next_debug_message;
#[cfg(feature = "ui-debug")]
use std::time::Duration;

/// Installs a panic hook that restores the terminal out of raw / alternate
/// mode and records the panic to `client_panic.log` before delegating to the
/// default hook. Without this, a panic while the alternate screen is active
/// leaves the message hidden and looks like an unexplained crash.
fn install_panic_hook() {
    use std::io::Write;

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen,);

        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("client_panic.log")
        {
            let _ = writeln!(
                file,
                "--- panic ---\n{info}\n{:?}",
                std::backtrace::Backtrace::force_capture()
            );
        }

        default_hook(info);
    }));
}

pub async fn run_ui() -> Result<()> {
    // ═══════════════════════════════════════════════════════════════════════
    // INITIALIZATION
    // ═══════════════════════════════════════════════════════════════════════

    let config = Config::load().context("Failed to load configuration")?;
    crate::i18n::set_language(config.i18n.language);
    crate::steel::warm_client_runtime();
    install_panic_hook();
    let mut terminal = TerminalCore::new().context("Failed to initialize terminal")?;
    let mut grpc_client = GrpcClient::new()
        .await
        .context("Failed to create GrpcClient")?;

    // Channels for async operations
    let (login_result_sender, mut login_result_receiver) = mpsc::channel::<LoginResult>(1);
    let (register_result_sender, mut register_result_receiver) = mpsc::channel::<RegisterResult>(1);
    let (save_table_result_sender, mut save_table_result_receiver) =
        mpsc::channel::<Result<String>>(1);
    let (save_logic_result_sender, mut save_logic_result_receiver) =
        mpsc::channel::<Result<String>>(1);
    let (save_validation_result_sender, mut save_validation_result_receiver) =
        mpsc::channel::<Result<String>>(1);
    let (save_form_result_sender, mut save_form_result_receiver) =
        mpsc::channel::<Result<crate::pages::forms::AsyncFormSaveResult>>(1);
    let (import_result_sender, mut import_result_receiver) = mpsc::channel::<ImportResult>(1);

    let mut event_handler = EventHandler::new(&config).context("Failed to create event handler")?;

    // Core state
    let mut router = Router::new();
    let mut buffer_state = BufferState::default();
    let mut app_state = AppState::new(
        login_result_sender.clone(),
        register_result_sender.clone(),
        save_table_result_sender.clone(),
        save_logic_result_sender.clone(),
        save_validation_result_sender.clone(),
        save_form_result_sender.clone(),
        import_result_sender.clone(),
    )
    .context("Failed to create initial app state")?;

    app_state
        .load_theme(&config.colors.theme)
        .context("Failed to load configured theme")?;

    // ═══════════════════════════════════════════════════════════════════════
    // AUTO-LOGIN CHECK
    // ═══════════════════════════════════════════════════════════════════════

    let mut auto_logged_in = false;
    match load_auth_data() {
        Ok(Some(stored_data)) => {
            app_state.auth_state.auth_token = Some(stored_data.access_token);
            app_state.auth_state.user_id = Some(stored_data.user_id);
            app_state.auth_state.role = Some(UserRole::map_from_string(&stored_data.role));
            app_state.auth_state.decoded_username = Some(stored_data.username);
            app_state.selected_profile = stored_data.selected_profile;
            grpc_client.set_auth_token(app_state.auth_state.auth_token.clone());
            auto_logged_in = true;
            info!("Auth data loaded from file. User is auto-logged in.");
        }
        Ok(None) => {
            info!("No stored auth data found. User will see intro/login.");
        }
        Err(e) => {
            error!("Failed to load auth data: {}", e);
        }
    }

    // ═══════════════════════════════════════════════════════════════════════
    // INITIAL APP SETUP
    // ═══════════════════════════════════════════════════════════════════════

    UiService::initialize_app_state(&mut grpc_client, &mut app_state)
        .await
        .context("Failed to initialize app state")?;

    let initial_view = AppView::Intro;
    let (_, focus_intent) = NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(initial_view.clone()),
        &mut router,
        &mut buffer_state,
    );
    if let Some(intent) = focus_intent {
        event_handler.tui.focus.apply_client_focus_intent(intent);
    }

    if auto_logged_in {
        buffer_state.sanitize_for_role(app_state.auth_state.role.as_ref());
        info!("Initial view set to {:?} due to stored auth.", initial_view);
    }

    // ═══════════════════════════════════════════════════════════════════════
    // MAIN LOOP STATE
    // ═══════════════════════════════════════════════════════════════════════

    let mut last_frame_time = Instant::now();
    let mut current_fps = 0.0;
    let mut needs_redraw = true;
    let mut prev_view_profile_name = app_state.current_view_profile_name.clone();
    let mut prev_view_table_name = app_state.current_view_table_name.clone();
    let mut previous_terminal_size =
        crossterm::terminal::size().context("Failed to read terminal size")?;

    // ═══════════════════════════════════════════════════════════════════════
    // MAIN EVENT LOOP
    // ═══════════════════════════════════════════════════════════════════════

    loop {
        let position_before_event = get_current_position(&router, &mut app_state);
        let mut event_processed = false;
        let terminal_size = crossterm::terminal::size().context("Failed to read terminal size")?;
        if terminal_size != previous_terminal_size {
            previous_terminal_size = terminal_size;
            needs_redraw = true;
        }

        // ───────────────────────────────────────────────────────────────────
        // ASYNC CHANNEL RECEIVERS
        // ───────────────────────────────────────────────────────────────────

        needs_redraw |= process_autocomplete_results(&router, &mut event_handler, &mut app_state);

        // ───────────────────────────────────────────────────────────────────
        // INPUT EVENT HANDLING
        // ───────────────────────────────────────────────────────────────────

        if terminal.poll_event(std::time::Duration::from_millis(1))? {
            let event = terminal
                .read_event()
                .context("Failed to read terminal event")?;
            event_processed = true;

            // Manual overlays (CommandBar, FindFilePalette, Picker) are
            // checked first. Canvas paste is handled automatically by the
            // tui-pages KeyHook system via handle_paste below.
            let handled_by_manual = {
                handle_manual_overlay_paste(
                    event.clone(),
                    &mut app_state,
                    &mut event_handler.tui.focus,
                    &mut event_handler.tui.commands,
                    &mut event_handler.navigation_state,
                    &grpc_client,
                )
            };
            if handled_by_manual {
                needs_redraw = true;
            } else if let crossterm_event::Event::Paste(text) = event {
                // Canvas widgets registered as KeyHooks (forms, textareas,
                // textinputs) handle paste automatically through the focus-aware
                // hook dispatch in tui-pages.
                let form_edit_before = active_form_edit_snapshot(&router, &app_state);
                let mut tui_state = ClientTuiState::new(
                    &mut app_state,
                    &mut router,
                    &mut buffer_state,
                    &mut terminal,
                    &mut grpc_client,
                    &mut event_handler.navigation_state,
                    &config,
                    event_handler.tui.focus.current_target(),
                );
                let output = event_handler
                    .tui
                    .handle_paste(&text, &mut tui_state)
                    .map_err(|error| anyhow::anyhow!(error.to_string()))?;
                needs_redraw |= !matches!(output.status, tui_pages::TuiPagesStatus::Cancelled);
                needs_redraw |= schedule_direct_form_hook_recompute_if_needed(
                    &mut app_state,
                    &router,
                    form_edit_before,
                );
            } else if let crossterm_event::Event::Key(key_event) = event {
                let form_edit_before = active_form_edit_snapshot(&router, &app_state);
                let router_view = router.current_as_view();
                let history_view = match (&router_view, buffer_state.get_active_view()) {
                    (AppView::Form(path), Some(active_view))
                        if active_view.form_path() == Some(path.as_str()) =>
                    {
                        active_view.clone()
                    }
                    _ => router_view,
                };
                event_handler.tui.buffer.update_history(history_view);
                let mut tui_state = ClientTuiState::new(
                    &mut app_state,
                    &mut router,
                    &mut buffer_state,
                    &mut terminal,
                    &mut grpc_client,
                    &mut event_handler.navigation_state,
                    &config,
                    event_handler.tui.focus.current_target(),
                );
                let _ = event_handler
                    .tui
                    .handle_key(key_event, &mut tui_state)
                    .map_err(|error| anyhow::anyhow!(error.to_string()))?;
                needs_redraw |= schedule_direct_form_hook_recompute_if_needed(
                    &mut app_state,
                    &router,
                    form_edit_before,
                );
                schedule_form_reference_suggestions(
                    key_event,
                    &router,
                    &mut app_state,
                    &grpc_client,
                    &event_handler.autocomplete_result_sender,
                );

                // 3. Sync UI feedback
                needs_redraw = true;
            } else if let crossterm_event::Event::Resize(_, _) = event {
                needs_redraw = true;
            }

            // SYNC FORM VIEW STATE (Coordinator cannot modify AppState)
            if let Some(path) = buffer_state.get_active_view().and_then(AppView::form_path) {
                app_state
                    .set_active_editor_instance(buffer_state.active_editor_instance().cloned());
                if let Some((profile, table)) = path.split_once('/') {
                    app_state.set_current_view_table(profile.to_string(), table.to_string());
                }
            } else {
                app_state.set_active_editor_instance(None);
            }

            if app_state.interaction.should_exit {
                return Ok(());
            }
        }

        // ───────────────────────────────────────────────────────────────────
        // ASYNC RESULT RECEIVERS
        // ───────────────────────────────────────────────────────────────────

        let page_loader_outcome = {
            needs_redraw |= process_login_result(
                &mut login_result_receiver,
                &mut router,
                &mut app_state,
                &mut grpc_client,
                &mut event_handler.tui.focus,
            );

            needs_redraw |= process_register_result(
                &mut register_result_receiver,
                &mut app_state,
                &mut router,
                &mut event_handler.tui.focus,
            );

            needs_redraw |= process_save_table_result(
                &mut save_table_result_receiver,
                &mut router,
                &mut app_state,
                &mut event_handler.tui.focus,
            );

            needs_redraw |= process_save_logic_result(
                &mut save_logic_result_receiver,
                &mut router,
                &mut app_state,
                &mut event_handler.tui.focus,
            );

            needs_redraw |= process_save_validation_result(
                &mut save_validation_result_receiver,
                &mut router,
                &mut app_state,
                &mut event_handler.tui.focus,
            );

            needs_redraw |= process_form_save_result(
                &mut save_form_result_receiver,
                &mut app_state,
                &mut event_handler.tui.focus,
            );

            needs_redraw |= process_import_result(
                &mut import_result_receiver,
                &mut router,
                &mut app_state,
                &mut event_handler.tui.focus,
            );

            needs_redraw |= sync_navigation_access(
                &mut router,
                &mut buffer_state,
                &mut event_handler.tui.focus,
                app_state.auth_state.role.as_ref(),
            );

            process_page_loaders(
                &mut grpc_client,
                &mut app_state,
                &config,
                &mut event_handler.tui.focus,
                &mut router,
                &mut buffer_state,
                &mut prev_view_profile_name,
                &mut prev_view_table_name,
                position_before_event,
            )
            .await?
        };
        let position_changed = page_loader_outcome.position_changed;
        needs_redraw |= page_loader_outcome.needs_redraw;

        if event_handler
            .tui
            .focus
            .get_dialog_data()
            .map(|dialog| dialog.is_loading)
            .unwrap_or(false)
            || app_state.forms_runtime.has_pending_work()
        {
            needs_redraw = true;
        }

        // ───────────────────────────────────────────────────────────────────
        // DEBUG STATE (feature-gated)
        // ───────────────────────────────────────────────────────────────────

        #[cfg(feature = "ui-debug")]
        {
            let can_display_next = match &app_state.debug_state {
                Some(current) => current.display_start_time.elapsed() >= Duration::from_secs(2),
                None => true,
            };

            if can_display_next {
                if let Some((new_message, is_error)) = pop_next_debug_message() {
                    app_state.debug_state = Some(DebugState {
                        displayed_message: new_message,
                        is_error,
                        display_start_time: Instant::now(),
                    });
                }
            }
        }

        // ───────────────────────────────────────────────────────────────────
        // CHECK FOR THEME-RELATED MESSAGE
        // ───────────────────────────────────────────────────────────────────

        if let Some(message) = app_state.interaction.pending_theme_message.take() {
            app_state.interaction.command_message = message;
            needs_redraw = true;
        }

        if let Some(message) = app_state.interaction.pending_command_message.take() {
            app_state.interaction.command_message = message;
            needs_redraw = true;
        }

        if event_processed || needs_redraw || position_changed {
            let current_dir = app_state.current_dir.clone();
            let theme = app_state.theme.clone();
            {
                let picker_visible = event_handler.tui.focus.with_picker(|_| ()).is_some();
                let current_focus = event_handler.tui.focus.current_target();
                let widgets = ActiveCanvasWidgets::new(&mut app_state, &mut router, current_focus);
                let mut cursor_behavior = event_handler.tui.default_cursor_behavior(&widgets);
                if picker_visible || event_handler.navigation_state.active {
                    cursor_behavior = DefaultCursorBehavior::Active { mode: AppMode::Ins };
                } else if matches!(
                    event_handler.tui.focus.current_target(),
                    Some(FocusTarget::CommandBar)
                ) {
                    cursor_behavior = DefaultCursorBehavior::InactiveUnderscore;
                }
                update_default_cursor_style(cursor_behavior)
                    .context("Failed to update terminal cursor style")?;
            }
            terminal
                .draw(|f| {
                    render_ui(
                        f,
                        &mut router,
                        &buffer_state,
                        &theme,
                        &mut event_handler.tui.focus,
                        &mut event_handler.navigation_state,
                        &current_dir,
                        current_fps,
                        &mut app_state,
                    );
                })
                .context("Terminal draw call failed")?;
            {
                let picker_visible = event_handler.tui.focus.with_picker(|_| ()).is_some();
                let current_focus = event_handler.tui.focus.current_target();
                let widgets = ActiveCanvasWidgets::new(&mut app_state, &mut router, current_focus);
                let mut cursor_behavior = event_handler.tui.default_cursor_behavior(&widgets);
                // Picker and find-file render app-owned text cursors.
                if picker_visible || event_handler.navigation_state.active {
                    cursor_behavior = DefaultCursorBehavior::Active { mode: AppMode::Ins };
                } else if matches!(
                    event_handler.tui.focus.current_target(),
                    Some(FocusTarget::CommandBar)
                ) {
                    cursor_behavior = DefaultCursorBehavior::InactiveUnderscore;
                }
                update_default_cursor_style(cursor_behavior)
                    .context("Failed to update terminal cursor style")?;
            }

            needs_redraw = false;
        }

        // FPS tracking
        let now = Instant::now();
        let frame_duration = now.duration_since(last_frame_time);
        last_frame_time = now;
        if frame_duration.as_secs_f64() > 1e-6 {
            current_fps = 1.0 / frame_duration.as_secs_f64();
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// HELPER FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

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

#[derive(Debug, Clone)]
struct FormEditSnapshot {
    path: String,
    editor_instance: EditorInstanceId,
    values: Vec<String>,
    computed_recompute_version: u64,
    current_field: usize,
    has_scripts: bool,
}

fn active_form_edit_snapshot(router: &Router, app_state: &AppState) -> Option<FormEditSnapshot> {
    let Page::Form(path) = &router.current else {
        return None;
    };
    let editor_instance = app_state.editor_instance_for_path(path);
    let editor = app_state.editor_for_instance_ref(&editor_instance)?;
    let form_state = editor.data_provider();
    Some(FormEditSnapshot {
        path: path.clone(),
        editor_instance,
        values: form_state.values.clone(),
        computed_recompute_version: form_state.computed_recompute_version,
        current_field: editor.current_field(),
        has_scripts: !form_state.table_scripts.is_empty(),
    })
}

fn schedule_direct_form_hook_recompute_if_needed(
    app_state: &mut AppState,
    router: &Router,
    before: Option<FormEditSnapshot>,
) -> bool {
    let Some(before) = before else {
        return false;
    };
    if !before.has_scripts {
        return false;
    }
    if !matches!(&router.current, Page::Form(path) if path == &before.path) {
        return false;
    }

    let Some(editor) = app_state.editor_for_instance(&before.editor_instance) else {
        return false;
    };

    let (version, snapshot) = {
        let form_state = editor.data_provider_mut();
        if form_state.values == before.values
            || form_state.computed_recompute_version != before.computed_recompute_version
        {
            return false;
        }

        crate::pages::forms::scripts::clear_dependent_script_fields(
            form_state,
            before.current_field,
        );
        let version = form_state.next_computed_recompute_version();
        (version, form_state.clone())
    };

    crate::pages::forms::runtime::schedule_debounced_local_recompute(
        app_state,
        before.path,
        before.editor_instance,
        snapshot,
        version,
    );
    true
}

fn sync_navigation_access(
    router: &mut Router,
    buffer_state: &mut BufferState,
    orchestrator: &mut ClientFocusManager,
    role: Option<&UserRole>,
) -> bool {
    let history_changed = buffer_state.sanitize_for_role(role);
    let target_view = buffer_state
        .get_active_view()
        .cloned()
        .unwrap_or_else(|| normalize_view_for_role(&AppView::Intro, role));

    if history_changed || !same_navigation_target(&router.current_as_view(), &target_view) {
        let (_, focus_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(target_view),
            router,
            buffer_state,
        );
        if let Some(intent) = focus_intent {
            orchestrator.apply_client_focus_intent(intent);
        }
        return true;
    }

    false
}

fn same_navigation_target(current: &AppView, target: &AppView) -> bool {
    match (current, target) {
        (current, target) if current.form_path().is_some() || target.form_path().is_some() => {
            current.form_path() == target.form_path()
        }
        (
            AppView::AddValidation {
                profile_name: current_profile,
                table_id: current_table_id,
                table_name: current_table_name,
                ..
            },
            AppView::AddValidation {
                profile_name: target_profile,
                table_id: target_table_id,
                table_name: target_table_name,
                ..
            },
        ) => {
            current_profile == target_profile
                && current_table_id == target_table_id
                && current_table_name == target_table_name
        }
        _ => current == target,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_validation_navigation_identity_ignores_selected_column() {
        let current = AppView::AddValidation {
            profile_name: "profile".to_string(),
            table_id: 1,
            table_name: "table".to_string(),
            target_column: "selected".to_string(),
        };
        let target = AppView::AddValidation {
            profile_name: "profile".to_string(),
            table_id: 1,
            table_name: "table".to_string(),
            target_column: "original".to_string(),
        };

        assert!(same_navigation_target(&current, &target));
    }

    #[test]
    fn form_navigation_identity_ignores_buffer_key() {
        let current = AppView::Form("profile/table".to_string());
        let target = AppView::FormBuffer {
            path: "profile/table".to_string(),
            key: 7,
        };

        assert!(same_navigation_target(&current, &target));
    }

    #[test]
    fn direct_form_hook_edit_schedules_debounced_recompute() {
        let mut app_state = AppState::new(
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
        )
        .expect("test AppState should initialize");
        let mut router = Router::new();
        router.go_to_form("profile/table");
        let mut form_state = crate::pages::forms::FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![
                crate::pages::forms::FieldDefinition {
                    original_display_name: "Input".to_string(),
                    display_name: "Input".to_string(),
                    data_key: "input".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
                crate::pages::forms::FieldDefinition {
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
        form_state.set_table_scripts(vec![crate::pages::forms::scripts::FormTableScript {
            id: 1,
            target_column: "output".to_string(),
            target_column_type: "text".to_string(),
            script: r#"(steel_get_column "table" "input")"#.to_string(),
            description: String::new(),
            dependencies: vec![crate::pages::forms::scripts::FormScriptDependency {
                target_table: "table".to_string(),
                kind: crate::pages::forms::scripts::FormScriptDependencyKind::ColumnAccess {
                    column: "input".to_string(),
                },
            }],
            client_evaluable: true,
        }]);
        app_state.replace_form_editor("profile/table", form_state);
        let before = active_form_edit_snapshot(&router, &app_state);
        app_state
            .form_state_for_path("profile/table")
            .expect("form state should exist")
            .set_field_value_with_mode(0, "changed".to_string(), true);

        assert!(schedule_direct_form_hook_recompute_if_needed(
            &mut app_state,
            &router,
            before,
        ));
        assert!(app_state.forms_runtime.has_pending_work());
    }
}
