// src/ui/handlers/ui.rs

use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::buffer::state::AppView;
use crate::buffer::state::BufferState;
use crate::config::binds::config::Config;
use crate::config::colors::themes::Theme;
use crate::config::storage::storage::load_auth_data;
use crate::dialog::{hide_dialog, show_dialog};
use crate::focus_manager::{FocusManagerExt, FocusTarget};
use crate::modes::general::command_navigation::NavigationState;
use crate::modes::handlers::event::{ClientTuiState, EventHandler};
use crate::navigation::{NavigationCoordinator, NavigationEvent};
use crate::navigation::{Page, Router};
use crate::pages::login;
use crate::pages::login::LoginResult;
use crate::pages::register;
use crate::pages::register::RegisterResult;
use crate::pages::forms::ReferenceSuggestionResult;
use crate::services::grpc_client::GrpcClient;
use crate::services::ui_service::UiService;
use crate::state::app::state::AppState;
use crate::state::pages::auth::normalize_view_for_role;
use crate::state::pages::auth::UserRole;
use crate::tui::terminal::TerminalCore;
use crate::ui::handlers::context::DialogPurpose;
use crate::ui::handlers::page_loaders::process_page_loaders;
use crate::ui::handlers::render::render_ui;
use anyhow::{Context, Result};
use tui_pages::canvas::{CursorManager, DataProvider, TextInputEventOutcome};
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

/// Installs a panic hook that restores the terminal out of raw / alternate
/// mode and records the panic to `client_panic.log` before delegating to the
/// default hook. Without this, a panic while the alternate screen is active
/// leaves the message hidden and looks like an unexplained crash.
fn install_panic_hook() {
    use std::io::Write;

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(
            std::io::stdout(),
            crossterm::terminal::LeaveAlternateScreen,
            crossterm::cursor::Show
        );

        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("client_panic.log")
        {
            let _ = writeln!(file, "--- panic ---\n{info}\n{:?}", std::backtrace::Backtrace::force_capture());
        }

        default_hook(info);
    }));
}

pub async fn run_ui() -> Result<()> {
    // ═══════════════════════════════════════════════════════════════════════
    // INITIALIZATION
    // ═══════════════════════════════════════════════════════════════════════

    let config = Config::load().context("Failed to load configuration")?;
    crate::steel::warm_client_runtime();
    let theme = Theme::from_str(&config.colors.theme);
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
    )
    .context("Failed to create initial app state")?;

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
                let mut orchestrator = InputOrchestrator::new(&mut event_handler.tui.focus);
                handle_manual_overlay_paste(
                    event.clone(),
                    &mut app_state,
                    &mut orchestrator,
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
                let canvas_keybindings = event_handler.canvas_keybindings.clone();
                let mut tui_state = ClientTuiState::new(
                    &mut app_state,
                    &mut router,
                    &mut buffer_state,
                    &mut terminal,
                    &mut grpc_client,
                    &mut event_handler.navigation_state,
                    &mut event_handler.tui.commands,
                    &mut event_handler.tui.focus,
                    &config,
                    canvas_keybindings,
                );
                let output = event_handler
                    .tui
                    .handle_paste(&text, &mut tui_state)
                    .map_err(|error| anyhow::anyhow!(error.to_string()))?;
                needs_redraw |= !matches!(output.status, tui_pages::TuiPagesStatus::Cancelled);
            } else if let crossterm_event::Event::Key(key_event) = event {
                event_handler.tui.buffer.update_history(router.current_as_view());
                let canvas_keybindings = event_handler.canvas_keybindings.clone();
                let mut tui_state = ClientTuiState::new(
                    &mut app_state,
                    &mut router,
                    &mut buffer_state,
                    &mut terminal,
                    &mut grpc_client,
                    &mut event_handler.navigation_state,
                    &mut event_handler.tui.commands,
                    &mut event_handler.tui.focus,
                    &config,
                    canvas_keybindings,
                );
                let _ = event_handler
                    .tui
                    .handle_key(key_event, &mut tui_state)
                    .map_err(|error| anyhow::anyhow!(error.to_string()))?;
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
            if let Some(AppView::Form(path)) = buffer_state.get_active_view() {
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
            let mut orchestrator = InputOrchestrator::new(&mut event_handler.tui.focus);

            needs_redraw |= process_login_result(
                &mut login_result_receiver,
                &mut router,
                &mut app_state,
                &mut grpc_client,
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
                &mut orchestrator,
            );

            needs_redraw |= process_save_logic_result(
                &mut save_logic_result_receiver,
                &mut router,
                &mut app_state,
                &mut orchestrator,
            );

            needs_redraw |= process_save_validation_result(
                &mut save_validation_result_receiver,
                &mut router,
                &mut app_state,
                &mut orchestrator,
            );

            needs_redraw |= process_form_save_result(
                &mut save_form_result_receiver,
                &mut app_state,
                &mut orchestrator,
            );

            needs_redraw |= sync_navigation_access(
                &mut router,
                &mut buffer_state,
                &mut orchestrator,
                app_state.auth_state.role.as_ref(),
            );

            process_page_loaders(
                &mut grpc_client,
                &mut app_state,
                &config,
                &mut orchestrator,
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
        // RENDER
        // ───────────────────────────────────────────────────────────────────

        if event_processed || needs_redraw || position_changed {
            let orchestrator = InputOrchestrator::new(&mut event_handler.tui.focus);
            update_cursor(
                &orchestrator,
                &router,
                &mut app_state,
                &event_handler.navigation_state,
                &mut terminal,
            )?;

            let current_dir = app_state.current_dir.clone();
            terminal
                .draw(|f| {
                    render_ui(
                        f,
                        &mut router,
                        &buffer_state,
                        &theme,
                        orchestrator.focus_manager,
                        &mut event_handler.navigation_state,
                        &current_dir,
                        current_fps,
                        &mut app_state,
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
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// HELPER FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════

/// Paste handler for app-specific overlays that are NOT managed by tui-pages KeyHooks.
///
/// KeyHooks registered via `canvas_form_editor_with_preset`, `canvas_textarea_widget_with_preset`,
/// `canvas_textinput_widget_with_preset` are handled automatically by `TuiApp::handle_paste`.
/// This function covers the remaining overlays: CommandBar, FindFilePalette, and Picker.
fn handle_manual_overlay_paste(
    event: crossterm_event::Event,
    app_state: &mut AppState,
    orchestrator: &mut InputOrchestrator<'_>,
    command_resolver: &mut tui_pages::CommandResolver<crate::interaction::action::ResolvedAction>,
    navigation_state: &mut NavigationState,
    grpc_client: &GrpcClient,
) -> bool {
    match event {
        crossterm_event::Event::Paste(text) => match orchestrator.focus().current_target() {
            Some(FocusTarget::CommandBar) => {
                if matches!(
                    app_state.interaction.command_input.input_mut().paste(&text),
                    TextInputEventOutcome::Handled
                ) {
                    command_resolver.touch();
                }
                true
            }
            Some(FocusTarget::FindFilePalette) => {
                if matches!(
                    navigation_state.paste(&text),
                    TextInputEventOutcome::Handled
                ) {
                    app_state.interaction.command_message.clear();
                }
                true
            }
            Some(FocusTarget::Picker) => {
                orchestrator.focus_manager.with_picker_mut(|picker| {
                    let _ = picker.paste(&text);
                    crate::pages::forms::picker::schedule_active_form_picker_search(
                        app_state,
                        grpc_client,
                        picker,
                    );
                });
                true
            }
            _ => false,
        },
        _ => false,
    }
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

/// Update cursor style based on current tui-pages focus.
fn update_cursor(
    orchestrator: &InputOrchestrator<'_>,
    router: &Router,
    app_state: &mut AppState,
    navigation_state: &NavigationState,
    terminal: &mut TerminalCore,
) -> Result<()> {
    let focus = orchestrator.focus_manager.current_target();
    // tracing::debug!("update_cursor: focus = {:?}, page = {:?}", focus, std::mem::discriminant(&router.current));

    match focus {
        Some(FocusTarget::CommandBar)
        | Some(FocusTarget::FindFilePalette)
        | Some(FocusTarget::Picker) => {
            match focus {
                Some(FocusTarget::CommandBar) => {
                    app_state
                        .interaction
                        .command_input
                        .input()
                        .update_cursor_style()?;
                }
                Some(FocusTarget::FindFilePalette) => {
                    navigation_state.input().update_cursor_style()?;
                }
                Some(FocusTarget::Picker) => {
                    if let Some(result) = orchestrator
                        .focus_manager
                        .with_picker(|picker| picker.input_ref().update_cursor_style())
                    {
                        result?;
                    } else {
                        return Ok(());
                    }
                }
                _ => {}
            }
            terminal.show_cursor()?;
        }
        Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_)) => {
            // Delegate to canvas cursor manager
            match &router.current {
                Page::Form(path) => {
                    if let Some(editor) = app_state.editor_for_path(path) {
                        let mode = editor.mode();
                        // tracing::debug!("editor.mode() = {:?}", mode);
                        let _ = CursorManager::update_for_mode(mode);
                        terminal.show_cursor()?;
                    } else {
                        tracing::debug!("No editor for path: {}", path);
                    }
                }
                Page::Login(p) => {
                    let _ = CursorManager::update_for_mode(p.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::Register(p) => {
                    let _ = CursorManager::update_for_mode(p.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::AddTable(page) => {
                    let _ = CursorManager::update_for_mode(page.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::AddValidation(page) => {
                    let _ = CursorManager::update_for_mode(page.mode());
                    terminal.show_cursor()?;
                }
                Page::AddValidationSet(page) => {
                    let _ = CursorManager::update_for_mode(page.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::AddValidationRule(page) => {
                    let _ = CursorManager::update_for_mode(page.editor.mode());
                    terminal.show_cursor()?;
                }
                Page::AddLogic(p) => {
                    if p.is_script_editor_focus(focus.as_ref()) {
                        let _ = CursorManager::update_for_mode(p.script_editor.mode());
                        terminal.show_cursor()?;
                    } else {
                        let _ = CursorManager::update_for_mode(p.editor.mode());
                        terminal.show_cursor()?;
                    }
                }
                _ => {}
            }
        }
        _ => {
            // Buttons, sidebar, etc.
            if matches!(
                router.current,
                Page::AddLogic(_)
                    | Page::AddValidation(_)
                    | Page::AddValidationSet(_)
                    | Page::AddValidationRule(_)
                    | Page::AddValidationRulePicker(_)
            ) {
                terminal.hide_cursor()?;
            } else {
                terminal.set_cursor_style(SetCursorStyle::SteadyUnderScore)?;
                terminal.show_cursor()?;
            }
        }
    }
    Ok(())
}

// ═══════════════════════════════════════════════════════════════════════════
// CHANNEL PROCESSORS
// ═══════════════════════════════════════════════════════════════════════════

fn process_autocomplete_results(
    router: &Router,
    event_handler: &mut EventHandler,
    app_state: &mut AppState,
) -> bool {
    match event_handler.autocomplete_result_receiver.try_recv() {
        Ok(result) => {
            if let Page::Form(path) = &router.current {
                if path != &result.path {
                    return true;
                }

                if let Some(editor) = app_state.editor_for_path(path) {
                    if editor.current_field() != result.field_index {
                        return true;
                    }

                    let current_query = editor.data_provider().field_value(result.field_index);
                    if current_query != result.query {
                        return true;
                    }

                    match result.result {
                        Ok(hits) => {
                            let suggestions = {
                                let form_state = editor.data_provider_mut();
                                form_state.autocomplete_suggestions = hits;
                                form_state.autocomplete_loading = false;
                                form_state.selected_suggestion_index =
                                    if form_state.autocomplete_suggestions.is_empty() {
                                        None
                                    } else {
                                        Some(0)
                                    };
                                form_state.suggestion_items_for_hits(
                                    &form_state.autocomplete_suggestions,
                                    &result.query,
                                )
                            };

                            if suggestions.is_empty() {
                                editor.dismiss_suggestions();
                            } else {
                                let _ = editor.trigger_suggestions();
                                editor.apply_suggestions(suggestions);
                            }
                        }
                        Err(error) => {
                            editor.data_provider_mut().autocomplete_loading = false;
                            editor.dismiss_suggestions();
                            app_state.interaction.command_message =
                                format!("Reference suggestions failed: {}", error);
                        }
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

fn schedule_form_reference_suggestions(
    key_event: crossterm_event::KeyEvent,
    router: &Router,
    app_state: &mut AppState,
    grpc_client: &GrpcClient,
    sender: &mpsc::UnboundedSender<ReferenceSuggestionResult>,
) {
    let changes_query = match key_event.code {
        crossterm_event::KeyCode::Char(_) => !key_event
            .modifiers
            .contains(crossterm_event::KeyModifiers::CONTROL),
        crossterm_event::KeyCode::Backspace | crossterm_event::KeyCode::Delete => true,
        _ => false,
    };
    if !changes_query {
        return;
    }

    let Page::Form(path) = &router.current else {
        return;
    };

    let Some(editor) = app_state.editor_for_path(path) else {
        return;
    };

    if editor.mode() != tui_pages::canvas::AppMode::Ins {
        return;
    }

    let field_index = editor.current_field();
    let (profile_name, table_name, query) = {
        let form_state = editor.data_provider_mut();
        let Some(field) = form_state.fields.get(field_index) else {
            return;
        };
        if !field.is_link {
            return;
        }
        let Some(target_table) = field.link_target_table.clone() else {
            return;
        };

        form_state.autocomplete_active = true;
        form_state.autocomplete_loading = true;
        form_state.selected_suggestion_index = None;

        (
            form_state.profile_name.clone(),
            target_table,
            form_state.values.get(field_index).cloned().unwrap_or_default(),
        )
    };

    let _ = editor.trigger_suggestions();

    let mut grpc_client = grpc_client.clone();
    let sender = sender.clone();
    let path = path.clone();
    tokio::spawn(async move {
        let result = grpc_client
            .search(profile_name, Some(table_name), query.clone(), Vec::new(), Some(25))
            .await
            .map(|response| response.hits)
            .map_err(|error| error.to_string());

        let _ = sender.send(ReferenceSuggestionResult {
            path,
            field_index,
            query,
            result,
        });
    });
}

fn process_login_result(
    receiver: &mut mpsc::Receiver<LoginResult>,
    router: &mut Router,
    app_state: &mut AppState,
    grpc_client: &mut GrpcClient,
    orchestrator: &mut InputOrchestrator<'_>,
) -> bool {
    let Page::Login(page) = &mut router.current else {
        // Drain the channel to prevent stale results
        let _ = receiver.try_recv();
        return false;
    };

    match receiver.try_recv() {
        Ok(result) => {
            let needs_redraw = login::handle_login_result(result, app_state, page, orchestrator);
            grpc_client.set_auth_token(app_state.auth_state.auth_token.clone());
            needs_redraw
        }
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
    orchestrator: &mut InputOrchestrator<'_>,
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
    orchestrator: &mut InputOrchestrator<'_>,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            hide_dialog(orchestrator);
            match result {
                Ok(ref success_message) => {
                    show_dialog(
                        orchestrator,
                        "Save Successful",
                        success_message,
                        vec!["OK".to_string()],
                        DialogPurpose::SaveTableSuccess,
                    );
                    if let Page::AddTable(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                        page.sync_editor_from_state();
                    }
                }
                Err(e) => {
                    // Surface the failure in a dialog so it can be read and
                    // fixed; OK just dismisses and keeps the page intact.
                    show_dialog(
                        orchestrator,
                        "Save Failed",
                        &format!("{:#}", e),
                        vec!["OK".to_string()],
                        DialogPurpose::LoginFailed,
                    );
                    app_state.interaction.command_message = format!("Save failed: {}", e);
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
    orchestrator: &mut InputOrchestrator<'_>,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            hide_dialog(orchestrator);
            match result {
                Ok(ref success_message) => {
                    show_dialog(
                        orchestrator,
                        "Save Successful",
                        success_message,
                        vec!["OK".to_string()],
                        DialogPurpose::SaveLogicSuccess,
                    );
                    if let Page::AddLogic(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                        page.sync_editor_from_state();
                    }
                }
                Err(e) => {
                    app_state.interaction.command_message = format!("Save failed: {}", e);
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

fn process_save_validation_result(
    receiver: &mut mpsc::Receiver<Result<String>>,
    router: &mut Router,
    app_state: &mut AppState,
    orchestrator: &mut InputOrchestrator<'_>,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            hide_dialog(orchestrator);
            match result {
                Ok(ref success_message) => {
                    show_dialog(
                        orchestrator,
                        "Save Successful",
                        success_message,
                        vec!["OK".to_string()],
                        DialogPurpose::SaveValidationSuccess,
                    );
                    if let Page::AddValidation(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                        page.sync_editor_from_state();
                        page.mark_assignments_saved();
                    } else if let Page::AddValidationRule(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                        page.sync_editor_from_state();
                    } else if let Page::AddValidationSet(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                        page.sync_editor_from_state();
                    }
                }
                Err(e) => {
                    app_state.interaction.command_message = format!("Save failed: {}", e);
                    show_dialog(
                        orchestrator,
                        "Save Error",
                        &e.to_string(),
                        vec!["OK".to_string()],
                        DialogPurpose::LoginFailed,
                    );
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Save validation result channel disconnected unexpectedly.");
            false
        }
    }
}

fn process_form_save_result(
    receiver: &mut mpsc::Receiver<Result<crate::pages::forms::AsyncFormSaveResult>>,
    app_state: &mut AppState,
    orchestrator: &mut InputOrchestrator<'_>,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            app_state.forms_runtime.finish_job();
            match result {
                Ok(save_result) => {
                    crate::pages::forms::apply_async_save_result(app_state, save_result)
                }
                Err(e) => {
                    app_state.interaction.command_message = format!("Save failed: {}", e);
                    show_dialog(
                        orchestrator,
                        "Save failed",
                        &format!("{:#}", e),
                        vec!["OK".to_string()],
                        DialogPurpose::SaveFormFailed,
                    );
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => {
            error!("Save form result channel disconnected unexpectedly.");
            false
        }
    }
}

fn sync_navigation_access(
    router: &mut Router,
    buffer_state: &mut BufferState,
    orchestrator: &mut InputOrchestrator<'_>,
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
            orchestrator.apply_focus_intent(intent);
        }
        return true;
    }

    false
}

fn same_navigation_target(current: &AppView, target: &AppView) -> bool {
    match (current, target) {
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
}
