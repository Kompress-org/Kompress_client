// src/ui/handlers/ui.rs

use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::buffer::state::AppView;
use crate::buffer::state::BufferState;
use crate::config::binds::config::Config;
use crate::config::colors::themes::Theme;
use crate::config::storage::storage::load_auth_data;
use crate::dialog::state::DialogData;
use crate::dialog::DialogFocusIntent;
use crate::executor::logic::ActionExecutor;
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::modes::handlers::event::EventHandler;
use crate::navigation::{NavigationCoordinator, NavigationEvent};
use crate::navigation::{Page, Router};
use crate::pages::admin::admin;
use crate::pages::admin::admin::loader;
use crate::pages::admin::AdminState;
use crate::pages::admin_panel::add_logic;
use crate::pages::admin_panel::add_table;
use crate::pages::forms;
use crate::pages::forms::{FieldDefinition, FormState};
use crate::pages::intro::IntroState;
use crate::pages::login;
use crate::pages::login::LoginFormState;
use crate::pages::login::LoginResult;
use crate::pages::register;
use crate::pages::register::RegisterFormState;
use crate::pages::register::RegisterResult;
use crate::services::grpc_client::GrpcClient;
use crate::services::ui_service::UiService;
use crate::state::app::state::AppState;
use crate::state::pages::auth::normalize_view_for_role;
use crate::state::pages::auth::AuthState;
use crate::state::pages::auth::UserRole;
use crate::tui::terminal::{EventReader, TerminalCore};
use crate::ui::handlers::context::DialogPurpose;
use crate::ui::handlers::render::render_ui;
use crate::utils::columns::filter_user_columns;
use anyhow::{Context, Result};
use canvas::CursorManager;
use crossterm::cursor::SetCursorStyle;
use crossterm::event as crossterm_event;
use std::time::Instant;
use tokio::sync::mpsc;
use tracing::{error, info};

#[cfg(feature = "ui-debug")]
use crate::state::app::state::DebugState;
#[cfg(feature = "ui-debug")]
use crate::utils::debug_logger::pop_next_debug_message;
#[cfg(feature = "ui-debug")]
use std::time::Duration;

pub async fn run_ui() -> Result<()> {
    // ═══════════════════════════════════════════════════════════════════════
    // INITIALIZATION
    // ═══════════════════════════════════════════════════════════════════════

    let config = Config::load().context("Failed to load configuration")?;
    let theme = Theme::from_str(&config.colors.theme);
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
    let (dialog_focus_sender, mut dialog_focus_receiver) =
        tokio::sync::mpsc::unbounded_channel::<DialogFocusIntent>();

    let mut event_handler = EventHandler::new(
        login_result_sender.clone(),
        register_result_sender.clone(),
        save_table_result_sender.clone(),
        save_logic_result_sender.clone(),
        grpc_client.clone(),
    )
    .await
    .context("Failed to create event handler")?;

    let event_reader = EventReader::new();

    // Core state
    let mut router = Router::new();
    let mut buffer_state = BufferState::default();
    let mut app_state = AppState::new(
        login_result_sender.clone(),
        register_result_sender.clone(),
        save_table_result_sender.clone(),
        save_logic_result_sender.clone(),
    )
    .context("Failed to create initial app state")?;
    let mut orchestrator = InputOrchestrator::new();

    app_state.ui.dialog.set_focus_sender(dialog_focus_sender);

    // ═══════════════════════════════════════════════════════════════════════
    // AUTO-LOGIN CHECK
    // ═══════════════════════════════════════════════════════════════════════

    let mut auto_logged_in = false;
    match load_auth_data() {
        Ok(Some(stored_data)) => {
            app_state.auth_state.auth_token = Some(stored_data.access_token);
            app_state.auth_state.user_id = Some(stored_data.user_id);
            app_state.auth_state.role = Some(UserRole::from_str(&stored_data.role));
            app_state.auth_state.decoded_username = Some(stored_data.username);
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
    // INITIAL FORM SETUP
    // ═══════════════════════════════════════════════════════════════════════

    let (initial_profile, initial_table, initial_columns_from_service) =
        UiService::initialize_app_state_and_form(&mut grpc_client, &mut app_state)
            .await
            .context("Failed to initialize app state and form")?;

    let initial_field_defs: Vec<FieldDefinition> =
        filter_user_columns(initial_columns_from_service)
            .into_iter()
            .map(|col_name| FieldDefinition {
                display_name: col_name.clone(),
                data_key: col_name,
                is_link: false,
                link_target_table: None,
            })
            .collect();

    let path = format!("{}/{}", initial_profile, initial_table);
    app_state.ensure_form_editor(&path, &config, || {
        FormState::new(
            initial_profile.clone(),
            initial_table.clone(),
            initial_field_defs,
        )
    });

    #[cfg(feature = "validation")]
    UiService::apply_validation1_for_form(&mut grpc_client, &mut app_state, &path)
        .await
        .ok();

    // Fetch initial count and register focus targets
    if let Some(form_state) = app_state.form_state_for_path(&path) {
        UiService::fetch_and_set_table_count(&mut grpc_client, form_state)
            .await
            .context(format!(
                "Failed to fetch initial count for table {}.{}",
                initial_profile, initial_table
            ))?;

        if form_state.total_count > 0 {
            if let Err(e) =
                UiService::load_table_data_by_position(&mut grpc_client, form_state).await
            {
                event_handler.command_message = format!("Error loading initial data: {}", e);
            }
        } else {
            form_state.reset_to_empty();
        }
    }

    let initial_view = AppView::Intro;
    let (_, focus_intent) = NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(initial_view.clone()),
        &mut router,
        &mut buffer_state,
    );
    if let Some(intent) = focus_intent {
        orchestrator.apply_focus_intent(intent);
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
    let mut table_just_switched = false;

    // ═══════════════════════════════════════════════════════════════════════
    // MAIN EVENT LOOP
    // ═══════════════════════════════════════════════════════════════════════

    loop {
        let position_before_event = get_current_position(&router, &mut app_state);
        let mut event_processed = false;

        // ───────────────────────────────────────────────────────────────────
        // ASYNC CHANNEL RECEIVERS
        // ───────────────────────────────────────────────────────────────────

        needs_redraw |= process_search_results(&mut event_handler, &mut app_state);
        needs_redraw |= process_autocomplete_results(&router, &mut event_handler, &mut app_state);

        if app_state.ui.show_search_palette {
            needs_redraw = true;
        }

        // ───────────────────────────────────────────────────────────────────
        // INPUT EVENT HANDLING (NEW SYSTEM)
        // ───────────────────────────────────────────────────────────────────

        if crossterm_event::poll(std::time::Duration::from_millis(1))? {
            let event = event_reader
                .read_event()
                .context("Failed to read terminal event")?;
            event_processed = true;

            if let crossterm_event::Event::Key(key_event) = event {
                // 1. Determine Intent (Pipeline + Decider)
                let resolution = orchestrator.determine_intent(
                    key_event,
                    &app_state,
                    &mut event_handler.pipeline,
                    &mut event_handler.command_pipeline,
                    &event_handler.dispatcher,
                    &router,
                    &config,
                );

                // 2. Execute (State mutations / Grpc calls)
                ActionExecutor::execute(
                    resolution,
                    &mut app_state,
                    &mut orchestrator,
                    &mut grpc_client,
                    &mut router,
                    &mut buffer_state,
                    &mut terminal,
                    &mut event_handler.command_pipeline,
                    &mut event_handler.navigation_state,
                    &config,
                );

                // 3. Sync UI feedback
                event_handler.command_message = app_state.interaction.command_message.clone();
                needs_redraw = true;
            }

            // SYNC FORM VIEW STATE (Coordinator cannot modify AppState)
            if let Some(AppView::Form(path)) = buffer_state.get_active_view() {
                if let Some((profile, table)) = path.split_once('/') {
                    app_state.set_current_view_table(profile.to_string(), table.to_string());
                }
            }

            if app_state.interaction.should_exit {
                return Ok(());
            }
        }

        // ───────────────────────────────────────────────────────────────────
        // ASYNC RESULT RECEIVERS
        // ───────────────────────────────────────────────────────────────────

        needs_redraw |= process_login_result(
            &mut login_result_receiver,
            &mut router,
            &mut app_state,
            &mut orchestrator,
        );

        needs_redraw |= process_register_result(
            &mut register_result_receiver,
            &mut app_state,
            &mut router,
            &mut orchestrator,
        );

        needs_redraw |= process_save_table_result(
            &mut save_table_result_receiver,
            &mut router,
            &mut app_state,
            &mut event_handler.command_message,
        );

        needs_redraw |= process_save_logic_result(
            &mut save_logic_result_receiver,
            &mut router,
            &mut app_state,
            &mut event_handler.command_message,
        );

        process_dialog_focus_intent(&mut dialog_focus_receiver, &mut orchestrator, &app_state);

        needs_redraw |= sync_navigation_access(
            &mut router,
            &mut buffer_state,
            &mut orchestrator,
            app_state.auth_state.role.as_ref(),
        );

        // ───────────────────────────────────────────────────────────────────
        // TABLE SWITCHING LOGIC
        // ───────────────────────────────────────────────────────────────────

        if let Page::Form(_) = &router.current {
            let (switched, redraw) = handle_table_switch(
                &mut grpc_client,
                &mut app_state,
                &config,
                &mut orchestrator,
                &mut prev_view_profile_name,
                &mut prev_view_table_name,
            )
            .await;
            table_just_switched = switched;
            needs_redraw |= redraw;
        }

        // ADMIN PAGE REFRESH (Coordinator does not perform async data loads)
        if let Some(AppView::Admin) = buffer_state.get_active_view() {
            if let Page::Admin(admin_state) = &mut router.current {
                if let Err(e) =
                    loader::refresh_admin_state(&mut grpc_client, &mut app_state, admin_state).await
                {
                    error!("Failed to refresh admin state: {}", e);
                    event_handler.command_message = format!("Error refreshing admin data: {}", e);
                }
            } else {
                router.go_to_admin();
            }
        }

        // NON-ADMIN PAGE REFRESH
        if let Some(AppView::NonAdmin) = buffer_state.get_active_view() {
            if let Page::NonAdmin(non_admin_state) = &mut router.current {
                if let Err(e) = crate::pages::admin::main::loader::refresh_non_admin_state(
                    &mut grpc_client,
                    &mut app_state,
                    non_admin_state,
                )
                .await
                {
                    error!("Failed to refresh non-admin state: {}", e);
                    event_handler.command_message =
                        format!("Error refreshing non-admin data: {}", e);
                } else if !non_admin_state.profiles.is_empty()
                    && !orchestrator.focus().is_inside_section()
                {
                    orchestrator.apply_focus_intent(FocusIntent::EnterSection {
                        item_count: non_admin_state.profiles.len(),
                    });
                }
            } else {
                router.go_to_non_admin();
            }
        }

        // ───────────────────────────────────────────────────────────────────
        // ADD LOGIC PAGE LOADERS
        // ───────────────────────────────────────────────────────────────────

        needs_redraw |=
            crate::pages::admin_panel::add_logic2::loader::process_pending_table_structure_fetch(
                &mut app_state,
                &mut router,
                &mut grpc_client,
                &mut event_handler.command_message,
            )
            .await
            .unwrap_or(false);

        if let Page::AddLogic(state) = &mut router.current {
            needs_redraw |= crate::pages::admin_panel::add_logic2::loader::maybe_fetch_columns_for_awaiting_table(
                &mut grpc_client,
                state,
                &mut event_handler.command_message,
            )
            .await
            .unwrap_or(false);
        }

        // ───────────────────────────────────────────────────────────────────
        // POSITION CHANGE HANDLING
        // ───────────────────────────────────────────────────────────────────

        let current_position = get_current_position(&router, &mut app_state);
        let position_changed = current_position != position_before_event;

        if let Page::Form(path) = &router.current {
            if !table_just_switched && position_changed && !app_state.is_canvas_edit_mode_at(path) {
                needs_redraw |= handle_position_change(
                    &mut grpc_client,
                    &mut app_state,
                    path,
                    &mut event_handler.command_message,
                )
                .await;
            }
        }

        if app_state.ui.dialog.is_loading {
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
        // RENDER
        // ───────────────────────────────────────────────────────────────────

        if event_processed || needs_redraw || position_changed {
            update_cursor(&orchestrator, &router, &mut app_state, &mut terminal)?;

            let current_dir = app_state.current_dir.clone();
            terminal
                .draw(|f| {
                    render_ui(
                        f,
                        &mut router,
                        &buffer_state,
                        &theme,
                        &orchestrator.focus_manager,
                        &event_handler.navigation_state,
                        &current_dir,
                        current_fps,
                        &app_state,
                    );
                })
                .context("Terminal draw call failed")?;

            needs_redraw = false;
        }

        // FPS tracking
        let now = Instant::now();
        let frame_duration = now.duration_since(last_frame_time);
        last_frame_time = now;
        if frame_duration.as_secs_f64() > 1e-6 {
            current_fps = 1.0 / frame_duration.as_secs_f64();
        }

        table_just_switched = false;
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

/// Update cursor style based on current focus (NEW SYSTEM - uses FocusTarget directly)
fn update_cursor(
    orchestrator: &InputOrchestrator,
    router: &Router,
    app_state: &mut AppState,
    terminal: &mut TerminalCore,
) -> Result<()> {
    let focus = orchestrator.focus_manager.current();
    // tracing::debug!("update_cursor: focus = {:?}, page = {:?}", focus, std::mem::discriminant(&router.current));

    match focus {
        Some(FocusTarget::CommandBar) | Some(FocusTarget::FindFilePalette) => {
            terminal.set_cursor_style(SetCursorStyle::SteadyBlock)?;
            terminal.show_cursor()?;
        }
        Some(FocusTarget::CanvasField(_)) => {
            // Delegate to canvas cursor manager
            match &router.current {
                Page::Form(path) => {
                    if let Some(editor) = app_state.editor_for_path(path) {
                        let mode = editor.mode();
                        // tracing::debug!("editor.mode() = {:?}", mode);
                        let _ = CursorManager::update_for_mode(mode);
                    } else {
                        tracing::debug!("No editor for path: {}", path);
                    }
                }
                Page::Login(p) => {
                    let _ = CursorManager::update_for_mode(p.editor.mode());
                }
                Page::Register(p) => {
                    let _ = CursorManager::update_for_mode(p.editor.mode());
                }
                Page::AddTable(p) => {
                    let _ = CursorManager::update_for_mode(p.editor.mode());
                }
                Page::AddTable2(p) => {
                    let _ = CursorManager::update_for_mode(p.editor.mode());
                }
                Page::AddLogic(p) => {
                    if p.is_script_editor_active() {
                        terminal.set_cursor_style(SetCursorStyle::SteadyBlock)?;
                        terminal.show_cursor()?;
                    } else {
                        let _ = CursorManager::update_for_mode(p.input_mode(focus.as_ref()));
                    }
                }
                _ => {}
            }
        }
        _ => {
            // Buttons, sidebar, etc.
            terminal.set_cursor_style(SetCursorStyle::SteadyUnderScore)?;
            terminal.show_cursor()?;
        }
    }
    Ok(())
}

// ═══════════════════════════════════════════════════════════════════════════
// CHANNEL PROCESSORS
// ═══════════════════════════════════════════════════════════════════════════

fn process_search_results(event_handler: &mut EventHandler, app_state: &mut AppState) -> bool {
    match event_handler.search_result_receiver.try_recv() {
        Ok(hits) => {
            info!("Search results received");
            if let Some(search_state) = app_state.search_state.as_mut() {
                search_state.results = hits;
                search_state.is_loading = false;
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Search result channel disconnected!");
            false
        }
    }
}

fn process_autocomplete_results(
    router: &Router,
    event_handler: &mut EventHandler,
    app_state: &mut AppState,
) -> bool {
    match event_handler.autocomplete_result_receiver.try_recv() {
        Ok(hits) => {
            if let Page::Form(path) = &router.current {
                if let Some(form_state) = app_state.form_state_for_path(path) {
                    if form_state.autocomplete_active {
                        form_state.autocomplete_suggestions = hits;
                        form_state.autocomplete_loading = false;
                        form_state.selected_suggestion_index =
                            if !form_state.autocomplete_suggestions.is_empty() {
                                Some(0)
                            } else {
                                None
                            };
                    }
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Autocomplete result channel disconnected!");
            false
        }
    }
}

fn process_login_result(
    receiver: &mut mpsc::Receiver<LoginResult>,
    router: &mut Router,
    app_state: &mut AppState,
    orchestrator: &mut InputOrchestrator,
) -> bool {
    let Page::Login(page) = &mut router.current else {
        // Drain the channel to prevent stale results
        let _ = receiver.try_recv();
        return false;
    };

    match receiver.try_recv() {
        Ok(result) => login::handle_login_result(result, app_state, page, orchestrator),
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Login result channel disconnected unexpectedly.");
            false
        }
    }
}

fn process_register_result(
    receiver: &mut mpsc::Receiver<RegisterResult>,
    app_state: &mut AppState,
    router: &mut Router,
    orchestrator: &mut InputOrchestrator,
) -> bool {
    // Only process if we're on the Register page
    let Page::Register(register_state) = &mut router.current else {
        // Drain the channel even if we're not on register page
        // to prevent stale results
        let _ = receiver.try_recv();
        return false;
    };

    match receiver.try_recv() {
        Ok(result) => {
            register::handle_registration_result(result, app_state, register_state, orchestrator)
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Register result channel disconnected unexpectedly.");
            false
        }
    }
}

fn process_save_table_result(
    receiver: &mut mpsc::Receiver<Result<String>>,
    router: &mut Router,
    app_state: &mut AppState,
    command_message: &mut String,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            app_state.ui.dialog.hide();
            match result {
                Ok(ref success_message) => {
                    app_state.ui.dialog.show(
                        "Save Successful",
                        success_message,
                        vec!["OK".to_string()],
                        DialogPurpose::SaveTableSuccess,
                    );
                    if let Page::AddTable(page) = &mut router.current {
                        page.state.has_unsaved_changes = false;
                    }
                    if let Page::AddTable2(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                        page.sync_editor_from_state();
                    }
                }
                Err(e) => {
                    *command_message = format!("Save failed: {}", e);
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Save table result channel disconnected unexpectedly.");
            false
        }
    }
}

fn process_save_logic_result(
    receiver: &mut mpsc::Receiver<Result<String>>,
    router: &mut Router,
    app_state: &mut AppState,
    command_message: &mut String,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            app_state.ui.dialog.hide();
            match result {
                Ok(ref success_message) => {
                    app_state.ui.dialog.show(
                        "Save Successful",
                        success_message,
                        vec!["OK".to_string()],
                        DialogPurpose::SaveTableSuccess,
                    );
                    if let Page::AddLogic(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                        page.sync_editor_from_state();
                    }
                }
                Err(e) => {
                    *command_message = format!("Save failed: {}", e);
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Save logic result channel disconnected unexpectedly.");
            false
        }
    }
}

fn process_dialog_focus_intent(
    receiver: &mut tokio::sync::mpsc::UnboundedReceiver<DialogFocusIntent>,
    orchestrator: &mut InputOrchestrator,
    app_state: &AppState,
) {
    while let Ok(intent) = receiver.try_recv() {
        match intent {
            DialogFocusIntent::Show(_buttons) => {
                tracing::info!(target: "ui_focus", "UI: Processing DialogFocusIntent::Show");
                let dialog = &app_state.ui.dialog;
                let data = DialogData {
                    title: dialog.dialog_title.clone(),
                    message: dialog.dialog_message.clone(),
                    buttons: dialog.dialog_buttons.clone(),
                    purpose: dialog.purpose,
                    is_loading: dialog.is_loading,
                };
                orchestrator.apply_focus_intent(FocusIntent::ShowDialog(data));
            }
            DialogFocusIntent::Hide => {
                tracing::info!(target: "ui_focus", "UI: Processing DialogFocusIntent::Hide");
                orchestrator.apply_focus_intent(FocusIntent::ClearOverlay);
            }
        }
    }
}

fn sync_navigation_access(
    router: &mut Router,
    buffer_state: &mut BufferState,
    orchestrator: &mut InputOrchestrator,
    role: Option<&UserRole>,
) -> bool {
    let history_changed = buffer_state.sanitize_for_role(role);
    let target_view = buffer_state
        .get_active_view()
        .cloned()
        .unwrap_or_else(|| normalize_view_for_role(&AppView::Intro, role));

    if history_changed || router.current_as_view() != target_view {
        let (_, focus_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(target_view),
            router,
            buffer_state,
        );
        if let Some(intent) = focus_intent {
            orchestrator.apply_focus_intent(intent);
        }
        return true;
    }

    false
}

// ═══════════════════════════════════════════════════════════════════════════
// TABLE SWITCHING
// ═══════════════════════════════════════════════════════════════════════════

async fn handle_table_switch(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    config: &Config,
    orchestrator: &mut InputOrchestrator,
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

    app_state.ui.dialog.show_loading(
        "Loading Table",
        &format!("Fetching data for {}.{}...", prof_name, tbl_name),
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
            app_state.ui.dialog.hide();
            *prev_profile = current_profile;
            *prev_table = current_table;

            #[cfg(feature = "validation")]
            if let (Some(prof), Some(tbl)) = (
                app_state.current_view_profile_name.as_ref(),
                app_state.current_view_table_name.as_ref(),
            ) {
                let p = format!("{}/{}", prof, tbl);
                UiService::apply_validation1_for_form(grpc_client, app_state, &p)
                    .await
                    .ok();
            }

            (true, true)
        }
        Err(e) => {
            app_state.ui.dialog.update_content(
                &format!("Error loading table: {}", e),
                vec!["OK".to_string()],
                DialogPurpose::LoginFailed,
            );
            app_state.current_view_profile_name = prev_profile.clone();
            app_state.current_view_table_name = prev_table.clone();
            (false, true)
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// POSITION CHANGE
// ═══════════════════════════════════════════════════════════════════════════

async fn handle_position_change(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    path: &str,
    command_message: &mut String,
) -> bool {
    let Some(form_state) = app_state.form_state_for_path(path) else {
        return false;
    };

    if form_state.current_position > form_state.total_count {
        form_state.reset_to_empty();
        *command_message = format!(
            "New entry for {}.{}",
            form_state.profile_name, form_state.table_name
        );
    } else {
        match UiService::load_table_data_by_position(grpc_client, form_state).await {
            Ok(load_message) => {
                if command_message.is_empty() || !load_message.starts_with("Error") {
                    *command_message = load_message;
                }
            }
            Err(e) => {
                *command_message = format!("Error loading data: {}", e);
            }
        }
    }

    true
}
