// src/ui/handlers/ui.rs

use crate::buffer::state::{AppView, BufferState, PaneEditors};
use crate::config::binds::config::Config;
use crate::config::form_navigation::FormNavigationConfig;
use crate::config::storage::ClientPaths;
use crate::config::storage::storage::{delete_auth_data, load_auth_data};
use crate::focus_manager::{ClientFocusManager, FocusManagerExt, FocusTarget};
use crate::modes::handlers::event::{ClientTuiState, EventHandler};
use crate::navigation::{NavigationCoordinator, NavigationEvent};
use crate::navigation::{Page, Router};
use crate::pages::change_password::ChangePasswordResult;
use crate::pages::import_export::import::logic::ImportResult;
use crate::pages::login::LoginResult;
use crate::pages::register::RegisterResult;
use crate::pages::widgets::ActivePageWidgets;
use crate::services::grpc_client::GrpcClient;
use crate::services::ui_service::UiService;
use crate::state::app::state::AppState;
use crate::state::pages::auth::UserRole;
use crate::state::pages::auth::normalize_view_for_role;
use crate::tui::terminal::TerminalCore;
use crate::ui::handlers::async_results::{
    process_change_password_result, process_form_save_result, process_import_result,
    process_login_result, process_register_result, process_save_logic_result,
    process_save_table_result, process_save_validation_result,
};
use crate::ui::handlers::autocomplete::{
    process_autocomplete_results, schedule_form_reference_suggestions,
};
use crate::ui::handlers::page_loaders::process_page_loaders;
use crate::ui::handlers::render::render_ui;
use anyhow::{Context, Result};
use crossterm::event as crossterm_event;
use std::time::Instant;
use tokio::sync::mpsc;
use tracing::{error, info};
use tui_pages::canvas::{
    AppMode, CanvasMutation, DefaultCursorBehavior, update_default_cursor_style,
};

fn active_semantic_data_menu(
    router: &mut Router,
    app_state: &AppState,
    focus: Option<&FocusTarget>,
    healthcheck_data: Option<(String, Vec<(String, String)>)>,
) -> Option<(String, Vec<(String, String)>)> {
    if healthcheck_data.is_some() {
        return healthcheck_data;
    }
    if let Page::Print(page) = &mut router.current {
        page.refresh_sources(app_state);
        return page.unresolved_target_data_menu();
    }
    if let Page::RateChoice(path) = &router.current {
        return app_state.rate_choices.pages.get(path).map(|page| page.data_menu());
    }
    if !matches!(
        focus,
        Some(FocusTarget::Component(_) | FocusTarget::InternalComponent(_))
    ) {
        return None;
    }
    let Page::Form(path) = &router.current else {
        return None;
    };
    let editor = app_state.editor_for_path_ref(path)?;
    let form = editor.data_provider();
    let field = editor.current_field();
    let (title, mut rows) = form.semantic_data_menu(field)?;
    if form.waiting_conversion(field) {
        let keys = app_state.keybindings.rows.iter()
            .filter(|row| row.name == "choose_rate" && !row.invalid)
            .map(|row| row.keys()).collect::<Vec<_>>().join(", ");
        rows.push((crate::tr!("rate-choose"), keys));
    }
    Some((title, rows))
}

#[cfg(feature = "ui-debug")]
use crate::state::app::state::DebugState;
#[cfg(feature = "ui-debug")]
use crate::utils::debug_logger::pop_next_debug_message;

/// Installs a panic hook that restores the terminal out of raw / alternate
/// mode and records the panic to `client_panic.log` before delegating to the
/// default hook. Without this, a panic while the alternate screen is active
/// leaves the message hidden and looks like an unexplained crash.
fn install_panic_hook(panic_log_path: std::path::PathBuf) {
    use std::io::Write;

    if let Some(parent) = panic_log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen,);

        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&panic_log_path)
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

    let client_paths = ClientPaths::discover().context("Failed to resolve client paths")?;
    client_paths
        .bootstrap_config()
        .context("Failed to initialize client configuration")?;
    let config = Config::load_from_path(&client_paths.config_file())
        .context("Failed to load configuration")?;
    let form_navigation =
        FormNavigationConfig::load_from_path(&client_paths.form_navigation_file())
            .context("Failed to load form navigation configuration")?;
    let action_macros_toml = std::fs::read_to_string(client_paths.macros_file())
        .context("Failed to load action macros")?;
    crate::i18n::set_language(config.i18n.language);
    crate::steel::warm_client_runtime();
    install_panic_hook(client_paths.panic_log_file());
    let mut terminal = TerminalCore::new().context("Failed to initialize terminal")?;
    let needs_connection = crate::connection_management::selected_id().is_err();
    let channel = if needs_connection {
        tonic::transport::Endpoint::from_static(komp_app::transport::DEFAULT_GRPC_ENDPOINT)
            .connect_lazy()
    } else {
        crate::connection_management::channel().await?
    };
    let mut grpc_client =
        GrpcClient::from_channel(channel).context("Failed to create GrpcClient")?;

    // Channels for async operations
    let (login_result_sender, mut login_result_receiver) = mpsc::channel::<LoginResult>(1);
    let (register_result_sender, mut register_result_receiver) = mpsc::channel::<RegisterResult>(1);
    let (change_password_result_sender, mut change_password_result_receiver) =
        mpsc::channel::<ChangePasswordResult>(1);
    let (save_table_result_sender, mut save_table_result_receiver) =
        mpsc::channel::<Result<String>>(1);
    let (save_logic_result_sender, mut save_logic_result_receiver) =
        mpsc::channel::<Result<String>>(1);
    let (save_validation_result_sender, mut save_validation_result_receiver) =
        mpsc::channel::<Result<String>>(1);
    let (save_form_result_sender, mut save_form_result_receiver) =
        mpsc::channel::<crate::pages::forms::AsyncFormSaveCompletion>(1);
    let (import_result_sender, mut import_result_receiver) = mpsc::channel::<ImportResult>(1);

    let fresh_state = || -> Result<AppState> {
        let mut state = AppState::new(
            login_result_sender.clone(),
            register_result_sender.clone(),
            change_password_result_sender.clone(),
            save_table_result_sender.clone(),
            save_logic_result_sender.clone(),
            save_validation_result_sender.clone(),
            save_form_result_sender.clone(),
            import_result_sender.clone(),
        )?;
        state.server_endpoint = crate::connection_management::endpoint()
            .unwrap_or_else(|_| komp_app::transport::DEFAULT_GRPC_ENDPOINT.into());
        state.form_navigation = form_navigation.clone();
        state.configure_output_directory(&config)?;
        state.load_theme(&config.colors.theme)?;
        let config_source = Config::config_path().ok().and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
        state.keybindings = crate::pages::keybindings::KeybindingsReport::build(&config, &config_source, &action_macros_toml);
        Ok(state)
    };
    let mut app_state = fresh_state().context("Failed to create initial app state")?;

    // ═══════════════════════════════════════════════════════════════════════
    // AUTO-LOGIN CHECK
    // ═══════════════════════════════════════════════════════════════════════

    let mut auto_logged_in = false;
    let mut restore_error = None;
    if !needs_connection {
        terminal.draw(|frame| {
            tui_pages::render_dialog(
                frame,
                frame.area(),
                &tui_pages::DialogData::<()>::loading(
                    "Connecting",
                    "Restoring your saved sign-in…",
                ),
                0,
                &tui_pages::DialogTheme::default(),
            );
        })?;
        if let Err(error) = crate::connection_management::restore().await {
            tracing::warn!("Saved session could not be restored: {error}");
            restore_error = Some(format!(
                "Saved sign-in could not be restored. Sign in again.\n{error:#}"
            ));
        }
        match load_auth_data() {
            Ok(Some(stored_data)) => {
                app_state.auth_state.auth_token = Some(stored_data.access_token.clone());
                app_state.auth_state.user_id = Some(stored_data.user_id.clone());
                app_state.auth_state.role = Some(UserRole::map_from_string(&stored_data.role));
                app_state.auth_state.decoded_username = Some(stored_data.username.clone());
                app_state.auth_state.timezone = Some(stored_data.timezone.clone());
                app_state.auth_state.phone_country = Some(stored_data.phone_country.clone());
                app_state.selected_profile = stored_data.selected_profile.clone();
                grpc_client.set_auth_token(app_state.auth_state.auth_token.clone());

                auto_logged_in = true;
                info!("Auth data loaded from file. User is auto-logged in.");
            }
            Ok(None) => {
                info!("No stored auth data found. User will see login.");
            }
            Err(e) => {
                error!("Failed to load auth data: {}", e);
                restore_error = Some(format!(
                    "Saved sign-in could not be loaded. Sign in again.\n{e:#}"
                ));
            }
        }
    }

    // ═══════════════════════════════════════════════════════════════════════
    // INITIAL APP SETUP
    // ═══════════════════════════════════════════════════════════════════════

    let requires_setup = if auto_logged_in {
        crate::connection_management::session()?.view()?.requires_security_setup
    } else {
        false
    };
    if auto_logged_in && !requires_setup {
        match UiService::initialize_app_state(&mut grpc_client, &mut app_state).await {
            Ok(()) => {}
            Err(error)
                if error.chain().any(|cause| {
                    cause
                        .downcast_ref::<tonic::Status>()
                        .is_some_and(|status| status.code() == tonic::Code::Unauthenticated)
                }) =>
            {
                error!("Stored authentication is no longer valid: {error:#}");
                app_state.auth_state = Default::default();
                app_state.selected_profile = None;
                grpc_client.set_auth_token(None);
                auto_logged_in = false;
                if let Err(delete_error) = delete_auth_data().await {
                    error!("Failed to delete invalid stored authentication: {delete_error}");
                }
            }
            Err(error) => return Err(error).context("Failed to initialize app state"),
        }
    }

    let initial_view = if needs_connection {
        crate::connection_management::startup_view()?
    } else if auto_logged_in && requires_setup {
        AppView::Security
    } else {
        AppView::Intro
    };
    // Guidance is optional, so a key table that cannot be read must not stop the app.
    let ui_guide = crate::ui_guide::TuiGuide::start(&config).unwrap_or_else(|error| {
        tracing::warn!("UI guide disabled: {error}");
        None
    });
    let mut event_handler =
        EventHandler::with_initial_view(&config, &action_macros_toml, initial_view.clone())
            .context("Failed to create event handler")?;
    let mut router = Router::new();
    let mut locked_workspace: Option<(AppState, Router, EventHandler)> = None;
    let (_, focus_intent) = NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(initial_view.clone()),
        &mut router,
        &mut event_handler.tui.buffer,
        &mut event_handler.pane_editors,
        &app_state,
    );
    if let Some(intent) = focus_intent {
        event_handler.tui.focus.apply_client_focus_intent(intent);
    }
    if let Some(message) = restore_error {
        crate::dialog::show_dialog(
            &mut event_handler.tui.focus,
            "Sign-in needed",
            &message,
            vec!["OK".into()],
            crate::ui::DialogPurpose::LoginFailed,
        );
    }

    if auto_logged_in {
        event_handler.pane_editors.sanitize_for_role(
            &mut event_handler.tui.buffer,
            app_state.auth_state.role.as_ref(),
        );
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

    let mut data_menu_view = event_handler.tui.buffer.get_active_view().cloned();
    loop {
        if let Page::Welcome(page) = &mut router.current {
            let status = page.connection.status;
            if let Some(verified) = page.connection.poll().await {
                let (remember, device_label) = crate::connection_management::login_options()?;
                crate::connection_management::switch_to(verified, remember, device_label).await?;
                return Ok(());
            }
            needs_redraw |= status != page.connection.status;
            if let Some(message) = page.connection.take_identity_confirmation() {
                crate::dialog::show_dialog(
                    &mut event_handler.tui.focus,
                    "Trust this server and reconnect?",
                    &message,
                    vec!["Cancel".into(), "Trust server and reconnect".into()],
                    crate::ui::DialogPurpose::TrustServerIdentity,
                );
                needs_redraw = true;
            }
            if page.connection.ready() {
                let (_, intent) = NavigationCoordinator::navigate(
                    NavigationEvent::NavigateTo(AppView::Intro),
                    &mut router,
                    &mut event_handler.tui.buffer,
                    &mut event_handler.pane_editors,
                    &app_state,
                );
                if let Some(intent) = intent {
                    event_handler.tui.focus.apply_client_focus_intent(intent);
                }
                needs_redraw = true;
            }
        }
        if let Page::Connections(page) = &mut router.current {
            match page.poll().await {
                Ok(Some(verified)) => {
                    let (remember, device_label) = page.login_options();
                    crate::connection_management::switch_to(verified, remember, device_label).await?;
                    return Ok(());
                }
                Ok(None) => {}
                Err(error) => app_state.interaction.command_message = format!("{error:#}"),
            }
            needs_redraw = true;
        }
        let position_before_event = get_current_position(&router, &mut app_state);
        if app_state.auth_state.auth_token.is_some() {
            if let Some(message) = crate::connection_management::session_failure()? {
                if let Some(user) = &app_state.auth_state.user_id {
                    crate::connection_management::preserve_account(user.clone())?;
                }
                let saved_state = std::mem::replace(&mut app_state, fresh_state()?);
                let saved_router = std::mem::replace(&mut router, Router::new());
                let saved_handler = std::mem::replace(
                    &mut event_handler,
                    EventHandler::new(&config, &action_macros_toml)?,
                );
                locked_workspace = Some((saved_state, saved_router, saved_handler));
                grpc_client.set_auth_token(None);
                let (_, intent) = NavigationCoordinator::navigate(
                    NavigationEvent::NavigateTo(AppView::Login),
                    &mut router,
                    &mut event_handler.tui.buffer,
                    &mut event_handler.pane_editors,
                    &app_state,
                );
                if let Some(intent) = intent {
                    event_handler.tui.focus.apply_client_focus_intent(intent);
                }
                app_state.interaction.command_message = message;
                needs_redraw = true;
            } else if let Some((mut saved_state, saved_router, saved_handler)) =
                locked_workspace.take()
            {
                saved_state.auth_state = std::mem::take(&mut app_state.auth_state);
                saved_state.profile_tree = std::mem::take(&mut app_state.profile_tree);
                app_state = saved_state;
                router = saved_router;
                event_handler = saved_handler;
                crate::connection_management::resumed_account()?;
                sync_navigation_access(
                    &mut router,
                    &mut event_handler.tui.buffer,
                    &mut event_handler.pane_editors,
                    &mut event_handler.tui.focus,
                    app_state.auth_state.role.as_ref(),
                    &app_state,
                );
                app_state.interaction.command_message =
                    "Session resumed. Your work has been preserved.".into();
                needs_redraw = true;
            }
        }
        if app_state.auth_state.auth_token.is_some()
            && crate::connection_management::session()?.view()?.requires_security_setup
            && !matches!(
                &router.current,
                crate::navigation::Page::Security(_)
                    | crate::navigation::Page::ChangePassword(_)
                    | crate::navigation::Page::SshAuth(_)
            )
        {
            crate::dialog::hide_dialog(&mut event_handler.tui.focus);
            let (_, intent) = NavigationCoordinator::navigate(
                NavigationEvent::NavigateTo(AppView::Security),
                &mut router,
                &mut event_handler.tui.buffer,
                &mut event_handler.pane_editors,
                &app_state,
            );
            if let Some(intent) = intent {
                event_handler.tui.focus.apply_client_focus_intent(intent);
            }
            needs_redraw = true;
        }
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
        if app_state.carry_picker.is_some() {
            let (changed, path) = crate::pages::forms::carry_picker::prepare(
                &mut app_state,
                &mut grpc_client,
                &mut event_handler.tui.focus,
            )
            .await;
            needs_redraw |= changed;
            if let Some(path) = path {
                let (_, intent) = NavigationCoordinator::navigate(
                    NavigationEvent::NavigateTo(AppView::Form(path)),
                    &mut router,
                    &mut event_handler.tui.buffer,
                    &mut event_handler.pane_editors,
                    &app_state,
                );
                app_state.set_active_editor_instance(None);
                if let Some(intent) = intent {
                    event_handler.tui.focus.apply_client_focus_intent(intent);
                }
            }
        }

        // ───────────────────────────────────────────────────────────────────
        // INPUT EVENT HANDLING
        // ───────────────────────────────────────────────────────────────────

        if terminal.poll_event(std::time::Duration::from_millis(1))? {
            let event = terminal
                .read_event()
                .context("Failed to read terminal event")?;
            event_processed = true;
            if matches!(
                &event,
                crossterm_event::Event::Key(_)
                    | crossterm_event::Event::Mouse(_)
                    | crossterm_event::Event::Paste(_)
            ) {
                crate::connection_management::activity();
            }

            if let crossterm_event::Event::Paste(text) = event {
                let output = {
                    let mut tui_state = ClientTuiState::new(
                        &mut app_state,
                        &mut router,
                        &mut terminal,
                        &mut grpc_client,
                        &mut event_handler.navigation_state,
                        &config,
                        &mut event_handler.pane_editors,
                        event_handler.tui.focus.current_target(),
                    );
                    event_handler
                        .tui
                        .handle_paste(&text, &mut tui_state)
                        .map_err(|tui_pages::TuiPagesError::Handler(error)| {
                            error.context("Failed to handle pasted input")
                        })?
                };
                if let Page::Form(path) = &router.current {
                    app_state.sync_form_grid_input(path);
                }
                handle_canvas_mutation(
                    output.canvas_mutation,
                    &router,
                    &mut app_state,
                    &mut grpc_client,
                );
                needs_redraw |= !matches!(output.status, tui_pages::TuiPagesStatus::Cancelled);
                schedule_form_reference_suggestions(
                    crossterm_event::KeyEvent::new(
                        crossterm_event::KeyCode::Char(' '),
                        crossterm_event::KeyModifiers::NONE,
                    ),
                    &router,
                    &mut app_state,
                    &grpc_client,
                    &event_handler.autocomplete_result_sender,
                );
            } else if let crossterm_event::Event::Key(key_event) = event {
                if let Page::Keybindings(page) = &mut router.current
                    && page.captures_raw()
                {
                    page.capture(key_event, &app_state.keybindings);
                    event_handler.tui.focus.apply_client_focus_intent(page.refresh(&app_state));
                    needs_redraw = true;
                    continue;
                }
                let output = {
                    let mut tui_state = ClientTuiState::new(
                        &mut app_state,
                        &mut router,
                        &mut terminal,
                        &mut grpc_client,
                        &mut event_handler.navigation_state,
                        &config,
                        &mut event_handler.pane_editors,
                        event_handler.tui.focus.current_target(),
                    );
                    event_handler
                        .tui
                        .handle_key(key_event, &mut tui_state)
                        .map_err(|tui_pages::TuiPagesError::Handler(error)| {
                            error.context("Failed to handle key input")
                        })?
                };
                if let Page::Form(path) = &router.current {
                    app_state.sync_form_grid_input(path);
                }
                handle_canvas_mutation(
                    output.canvas_mutation,
                    &router,
                    &mut app_state,
                    &mut grpc_client,
                );
                app_state.interaction.keybinding_menu = if config.key_menu.show_keybindings {
                    crate::key_menu::from_input_status(
                        event_handler.tui.input_prefix(),
                        &output.status,
                    )
                } else {
                    None
                };
                if get_current_position(&router, &mut app_state) != position_before_event {
                    event_handler.tui.reset_input_routing();
                }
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
            if let Some(path) = event_handler
                .tui
                .buffer
                .get_active_view()
                .and_then(AppView::form_path)
            {
                app_state.set_active_editor_instance(
                    event_handler
                        .pane_editors
                        .active(&event_handler.tui.buffer)
                        .cloned(),
                );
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

        needs_redraw |= crate::security::poll(
            &mut router,
            &mut app_state,
            &mut grpc_client,
            &mut event_handler.tui.focus,
        )
        .await;
        needs_redraw |= crate::ssh_auth::logic::poll(
            &mut router,
            &mut app_state,
            &mut grpc_client,
            &mut event_handler.tui.focus,
            &mut event_handler.tui.buffer,
            &mut event_handler.pane_editors,
        )
        .await;

        let page_loader_outcome = {
            needs_redraw |= process_login_result(
                &mut login_result_receiver,
                &mut router,
                &mut app_state,
                &mut grpc_client,
                &mut event_handler.tui.focus,
                &mut event_handler.tui.buffer,
                &mut event_handler.pane_editors,
            )
            .await;

            needs_redraw |= process_register_result(
                &mut register_result_receiver,
                &mut app_state,
                &mut router,
                &mut event_handler.tui.focus,
            );

            if locked_workspace.is_none() {
                needs_redraw |= process_change_password_result(
                    &mut change_password_result_receiver,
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

                let (save_needs_redraw, action_macro_completion) = process_form_save_result(
                    &mut save_form_result_receiver,
                    &mut app_state,
                    &grpc_client,
                    &mut event_handler.tui.focus,
                );
                needs_redraw |= save_needs_redraw;
                if let Some((ticket, succeeded)) = action_macro_completion {
                    let current_focus = event_handler.tui.focus.current_target();
                    let resume = {
                        let mut tui_state = ClientTuiState::new(
                            &mut app_state,
                            &mut router,
                            &mut terminal,
                            &mut grpc_client,
                            &mut event_handler.navigation_state,
                            &config,
                            &mut event_handler.pane_editors,
                            current_focus,
                        );
                        event_handler
                            .tui
                            .resume_action_macro(ticket, succeeded, &mut tui_state)
                            .map_err(|tui_pages::TuiPagesError::Handler(error)| {
                                error.context("Failed to resume action macro")
                            })?
                    };
                    if matches!(
                        resume,
                        tui_pages::ActionMacroResume::Completed {
                            quit_requested: true
                        }
                    ) {
                        app_state.interaction.should_exit = true;
                    }
                }

                needs_redraw |= process_import_result(
                    &mut import_result_receiver,
                    &mut router,
                    &mut app_state,
                    &mut event_handler.tui.focus,
                );
            }

            needs_redraw |= sync_navigation_access(
                &mut router,
                &mut event_handler.tui.buffer,
                &mut event_handler.pane_editors,
                &mut event_handler.tui.focus,
                app_state.auth_state.role.as_ref(),
                &app_state,
            );

            process_page_loaders(
                &mut grpc_client,
                &mut app_state,
                &config,
                &mut event_handler.tui.focus,
                &mut router,
                &mut event_handler.tui.buffer,
                &mut event_handler.pane_editors,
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
                if let Some((new_message, is_error)) = pop_next_debug_message()? {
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
                let command_bar_focused = matches!(
                    current_focus,
                    Some(FocusTarget::Overlay(
                        crate::focus_manager::Control::CommandBar
                    ))
                );
                let widgets = ActivePageWidgets::new(&mut app_state, &mut router, current_focus);
                event_handler.tui.refresh_page(&widgets);
                let mut cursor_behavior = event_handler.tui.default_cursor_behavior(&widgets);
                if picker_visible || event_handler.navigation_state.active || command_bar_focused {
                    cursor_behavior = DefaultCursorBehavior::Active { mode: AppMode::Ins };
                }
                update_default_cursor_style(cursor_behavior)
                    .context("Failed to update terminal cursor style")?;
            }
            let active_view = event_handler.tui.buffer.get_active_view().cloned();
            if active_view != data_menu_view {
                app_state.interaction.data_menu.clear();
                data_menu_view = active_view;
            }
            let healthcheck_data = event_handler.tui.focus.with_picker(crate::pages::healthcheck::data_menu).flatten();
            let semantic_data = active_semantic_data_menu(
                &mut router,
                &app_state,
                event_handler.tui.focus.current_target().as_ref(),
                healthcheck_data,
            );
            match semantic_data {
                Some((title, rows)) => app_state.interaction.data_menu.set_automatic(title, rows),
                None => app_state.interaction.data_menu.clear_automatic(),
            }
            if let Some(guide) = &ui_guide {
                guide.publish(&router, &app_state, &event_handler.tui.focus, &grpc_client);
            }
            terminal
                .draw(|f| {
                    render_ui(
                        f,
                        &mut router,
                        &event_handler.tui.buffer,
                        &event_handler.pane_editors,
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
                let command_bar_focused = matches!(
                    current_focus,
                    Some(FocusTarget::Overlay(
                        crate::focus_manager::Control::CommandBar
                    ))
                );
                let widgets = ActivePageWidgets::new(&mut app_state, &mut router, current_focus);
                let mut cursor_behavior = event_handler.tui.default_cursor_behavior(&widgets);
                // Picker, find-file, and command bar render app-owned text cursors.
                if picker_visible || event_handler.navigation_state.active || command_bar_focused {
                    cursor_behavior = DefaultCursorBehavior::Active { mode: AppMode::Ins };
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

fn handle_canvas_mutation(
    mutation: Option<CanvasMutation>,
    router: &Router,
    app_state: &mut AppState,
    grpc_client: &mut GrpcClient,
) {
    let Some(CanvasMutation::FormEditor {
        id: crate::focus_manager::FORM_EDITOR,
        field_index,
        content_changed,
        field_changed,
    }) = mutation
    else {
        return;
    };
    let Page::Form(path) = &router.current else {
        return;
    };

    crate::pages::forms::logic::handle_form_editor_hook_change(
        app_state,
        grpc_client,
        path,
        field_index,
        content_changed,
        field_changed,
    );
}

fn sync_navigation_access(
    router: &mut Router,
    buffer_state: &mut BufferState,
    pane_editors: &mut PaneEditors,
    orchestrator: &mut ClientFocusManager,
    role: Option<&UserRole>,
    app_state: &AppState,
) -> bool {
    let history_changed = pane_editors.sanitize_for_role(buffer_state, role);
    let target_view = buffer_state
        .get_active_view()
        .cloned()
        .unwrap_or_else(|| normalize_view_for_role(&AppView::Intro, role));

    if history_changed || !same_navigation_target(&router.current_as_view(), &target_view) {
        let (_, focus_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(target_view),
            router,
            buffer_state,
            pane_editors,
            &app_state,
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
}
