// src/modes/handlers/event.rs
use crate::config::binds::config::Config;
use crate::input::action::{AppAction, BufferAction, CoreAction};
use crate::input_pipeline::pipeline::InputPipeline;
use crate::input_pipeline::response::PipelineResponse;
use crate::buffer::{AppView, BufferState, switch_buffer, toggle_buffer_list};
use crate::sidebar::toggle_sidebar;
use crate::search::event::handle_search_palette_event;
use crate::pages::admin_panel::add_logic;
use crate::pages::admin_panel::add_table;
use crate::pages::register::suggestions::RoleSuggestionsProvider;
use crate::pages::admin::main::logic::handle_admin_navigation;
use crate::pages::admin::admin;
use crate::modes::general::command_navigation::{
    handle_command_navigation_event, NavigationState,
};
use crate::modes::{
    common::{command_mode, commands::CommandHandler},
    general::navigation,
    handlers::mode_manager::{AppMode, ModeManager},
};
use crate::services::auth::AuthClient;
use crate::services::grpc_client::GrpcClient;
use canvas::AppMode as CanvasMode;
use canvas::DataProvider;
use crate::modes::handlers::dialog_event;
use crate::state::app::state::AppState;
use crate::pages::admin::AdminState;
use crate::state::pages::auth::AuthState;
use crate::state::pages::auth::UserRole;
use crate::pages::login::LoginState;
use crate::pages::register::RegisterState;
use crate::pages::intro::IntroState;
use crate::pages::login;
use crate::pages::register;
use crate::pages::intro;
use crate::pages::login::logic::LoginResult;
use crate::pages::register::RegisterResult;
use crate::pages::{Router, Page};
use crate::pages::intro::IntroOutcome;
use crate::movement::MovementAction;
use crate::dialog;
use crate::pages::forms;
use crate::pages::forms::FormState;
use crate::pages::forms::logic::{save, revert, SaveOutcome};
use crate::search::state::SearchState;
use crate::tui::{
    terminal::core::TerminalCore,
};
use crate::ui::handlers::context::UiContext;
use canvas::KeyEventOutcome;
use canvas::SuggestionsProvider;
use anyhow::Result;
use common::proto::komp_ac::search::search_response::Hit;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use crate::input_pipeline::key_chord::KeyChord;
use tokio::sync::mpsc;
use tokio::sync::mpsc::unbounded_channel;
use tracing::info;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventOutcome {
    Ok(String),
    Exit(String),
    DataSaved(SaveOutcome, String),
    ButtonSelected { context: UiContext, index: usize },
    TableSelected { path: String },
    CommandFindFilePalette,
}

impl EventOutcome {
    pub fn get_message_if_ok(&self) -> String {
        match self {
            EventOutcome::Ok(msg) => msg.clone(),
            _ => String::new(),
        }
    }
}

pub struct EventHandler {
    pub command_mode: bool,
    pub command_input: String,
    pub command_message: String,
    pub pipeline: InputPipeline,
    pub dispatcher: InputDispatcher,
    pub edit_mode_cooldown: bool,
    pub ideal_cursor_column: usize,
    pub auth_client: AuthClient,
    pub grpc_client: GrpcClient,
    pub login_result_sender: mpsc::Sender<LoginResult>,
    pub register_result_sender: mpsc::Sender<RegisterResult>,
    pub save_table_result_sender: add_table::nav::SaveTableResultSender,
    pub save_logic_result_sender: add_logic::nav::SaveLogicResultSender,
    pub navigation_state: NavigationState,
    pub search_result_sender: mpsc::UnboundedSender<Vec<Hit>>,
    pub search_result_receiver: mpsc::UnboundedReceiver<Vec<Hit>>,
    pub autocomplete_result_sender: mpsc::UnboundedSender<Vec<Hit>>,
    pub autocomplete_result_receiver: mpsc::UnboundedReceiver<Vec<Hit>>,
}

impl EventHandler {
    pub async fn new(
        login_result_sender: mpsc::Sender<LoginResult>,
        register_result_sender: mpsc::Sender<RegisterResult>,
        save_table_result_sender: add_table::nav::SaveTableResultSender,
        save_logic_result_sender: add_logic::nav::SaveLogicResultSender,
        grpc_client: GrpcClient,
    ) -> Result<Self> {
        let (search_tx, search_rx) = unbounded_channel();
        let (autocomplete_tx, autocomplete_rx) = unbounded_channel();
        Ok(EventHandler {
            command_mode: false,
            command_input: String::new(),
            command_message: String::new(),
            edit_mode_cooldown: false,
            ideal_cursor_column: 0,
            auth_client: AuthClient::with_channel(
                grpc_client.channel()
            ).await?,
            grpc_client,
            login_result_sender,
            register_result_sender,
            save_table_result_sender,
            save_logic_result_sender,
            navigation_state: NavigationState::new(),
            search_result_sender: search_tx,
            search_result_receiver: search_rx,
            pipeline: InputPipeline::new(400),
            dispatcher: InputDispatcher::new(),
            autocomplete_result_sender: autocomplete_tx,
            autocomplete_result_receiver: autocomplete_rx,
        })
    }

    pub fn is_navigation_active(&self) -> bool {
        self.navigation_state.active
    }

    pub fn activate_find_file(&mut self, options: Vec<String>) {
        self.navigation_state.activate_find_file(options);
    }

    // Helper functions - replace the removed event_helper functions
    fn get_current_field_for_state(&self, router: &Router, app_state: &AppState) -> usize {
        match &router.current {
            Page::Login(state) => state.current_field(),
            Page::Register(state) => state.current_field(),
            Page::Form(path) => app_state
                .editor_for_path_ref(path)
                .map(|e| e.data_provider().current_field())
                .unwrap_or(0),
            _ => 0,
        }
    }

    fn get_current_cursor_pos_for_state(&self, router: &Router, app_state: &AppState) -> usize {
        match &router.current {
            Page::Login(state) => state.current_cursor_pos(),
            Page::Register(state) => state.current_cursor_pos(),
            Page::Form(path) => app_state
                .form_state_for_path_ref(path)
                .map(|fs| fs.current_cursor_pos())
                .unwrap_or(0),
            _ => 0,
        }
    }

    fn get_has_unsaved_changes_for_state(&self, router: &Router, app_state: &AppState) -> bool {
        match &router.current {
            Page::Login(state) => state.has_unsaved_changes(),
            Page::Register(state) => state.has_unsaved_changes(),
            Page::Form(path) => app_state
                .form_state_for_path_ref(path)
                .map(|fs| fs.has_unsaved_changes())
                .unwrap_or(false),
            _ => false,
        }
    }

    fn get_current_input_for_state<'a>(
        &'a self,
        router: &'a Router,
        app_state: &'a AppState,
    ) -> &'a str {
        match &router.current {
            Page::Login(state) => state.get_current_input(),
            Page::Register(state) => state.get_current_input(),
            Page::Form(path) => app_state
                .form_state_for_path_ref(path)
                .map(|fs| fs.get_current_input())
                .unwrap_or(""),
            _ => "",
        }
    }

    fn set_current_cursor_pos_for_state(
        &mut self,
        router: &mut Router,
        app_state: &mut AppState,
        pos: usize,
    ) {
        match &mut router.current {
            Page::Login(state) => state.set_current_cursor_pos(pos),
            Page::Register(state) => state.set_current_cursor_pos(pos),
            Page::Form(path) => {
                if let Some(fs) = app_state.form_state_for_path(path) {
                    fs.set_current_cursor_pos(pos);
                }
            }
            _ => {},
        }
    }

    fn get_cursor_pos_for_mixed_state(&self, router: &Router, app_state: &AppState) -> usize {
        match &router.current {
            Page::Login(state) => state.current_cursor_pos(),
            Page::Register(state) => state.current_cursor_pos(),
            Page::Form(path) => app_state
                .form_state_for_path_ref(path)
                .map(|fs| fs.current_cursor_pos())
                .unwrap_or(0),
            _ => 0,
        }
    }

    pub async fn handle_event(
        &mut self,
        event: Event,
        config: &Config,
        terminal: &mut TerminalCore,
        command_handler: &mut CommandHandler,
        auth_state: &mut AuthState,
        buffer_state: &mut BufferState,
        app_state: &mut AppState,
        router: &mut Router,
    ) -> Result<EventOutcome> {
        if app_state.ui.show_search_palette {
            if let Event::Key(key_event) = event {
                info!("RAW KEY (overlay: search): code={:?} mods={:?}", key_event.code, key_event.modifiers);
                if let Some(message) = handle_search_palette_event(
                    key_event,
                    app_state,
                    &mut self.grpc_client,
                    self.search_result_sender.clone(),
                ).await? {
                    return Ok(EventOutcome::Ok(message));
                }
                return Ok(EventOutcome::Ok(String::new()));
            }
        }

        let current_mode = ModeManager::derive_mode(app_state, self, router);

        // Navigation state override (Palette navigation)
        if current_mode == AppMode::General && self.navigation_state.active {
            if let Event::Key(key_event) = event {
                let outcome = handle_command_navigation_event(
                    &mut self.navigation_state,
                    key_event,
                    config,
                ).await?;

                if !self.navigation_state.active {
                    self.command_message = outcome.get_message_if_ok();
                }
                app_state.update_mode(ModeManager::derive_mode(app_state, self, router));
                return Ok(outcome);
            }
        }

        app_state.update_mode(current_mode);

        // Update buffer history
        let current_view = match &router.current {
            Page::Intro(_) => AppView::Intro,
            Page::Login(_) => AppView::Login,
            Page::Register(_) => AppView::Register,
            Page::Admin(_) => AppView::Admin,
            Page::AddLogic(_) => AppView::AddLogic,
            Page::AddTable(_) => AppView::AddTable,
            Page::Form(path) => AppView::Form(path.clone()),
        };
        buffer_state.update_history(current_view);

        if app_state.ui.dialog.dialog_show {
            return dialog_event::handle_dialog_result(&event, config, app_state, buffer_state, router).await;
        }

        if let Event::Key(key_event) = event {
            info!("RAW KEY: code={:?} mods={:?}", key_event.code, key_event.modifiers);

            // 1. Determine Mode Stack for Pipeline
            let mode_stack = if self.command_mode {
                vec!["command".to_string(), "common".to_string()]
            } else if app_state.is_canvas_edit_mode() {
                vec!["edit".to_string(), "common".to_string()]
            } else {
                vec!["read_only".to_string(), "common".to_string(), "global".to_string()]
            };

            // 2. Process through Universal Input Pipeline
            let response = self.pipeline.process(key_event, mode_stack, config);

            // 3. Prepare Context for Action Decider
            let mut action_ctx = ActionContext {
                app_state,
                router,
                buffer_state,
                auth_state,
                terminal,
                grpc_client: &mut self.grpc_client,
                auth_client: &mut self.auth_client,
            };

            // 4. Resolve Pipeline Response
            match response {
                PipelineResponse::Execute(action) => {
                    info!("Pipeline Matched: {}", action);

                    // Special handling for legacy command execution
                    if action == "command_execute" {
                        let outcome = self.execute_command(key_event, config, terminal, command_handler, app_state, router).await?;
                        return Ok(outcome);
                    }

                    // Dispatch to Action Decider
                    if let Some(outcome) = self.dispatcher.handle_response(PipelineResponse::Execute(action), &mut action_ctx).await? {
                        return Ok(outcome);
                    }
                }
                PipelineResponse::Wait(hints) => {
                    info!("Sequence Pending. Hints: {:?}", hints);
                    // Placeholder for Discovery Menu (Which-Key)
                    return Ok(EventOutcome::Ok(String::new()));
                }
                PipelineResponse::Cancel => {
                    info!("Sequence Canceled");
                    return Ok(EventOutcome::Ok(String::new()));
                }
                PipelineResponse::Type(chord) => {
                    // Handle character insertion for command mode
                    if self.command_mode {
                        if let KeyCode::Char(c) = chord.code {
                            self.command_input.push(c);
                            return Ok(EventOutcome::Ok(String::new()));
                        }
                        return Ok(EventOutcome::Ok(String::new()));
                    }

                    // For General mode, fall through to raw page-specific handlers below
                }
            }

            // 5. Fallback: Page-specific Raw Key Handling (Focus-based)
            // This handles text input into form fields or canvas editing
            if !self.command_mode && !self.navigation_state.active {
                match &mut router.current {
                    Page::Login(login_page) => {
                        let outcome = login::event::handle_login_event(event.clone(), app_state, login_page)?;
                        if !outcome.get_message_if_ok().is_empty() { return Ok(outcome); }
                    }
                    Page::Register(register_page) => {
                        let outcome = crate::pages::register::event::handle_register_event(event.clone(), app_state, register_page)?;
                        if !outcome.get_message_if_ok().is_empty() { return Ok(outcome); }
                    }
                    Page::Form(path) => {
                        let outcome = forms::event::handle_form_event(event.clone(), app_state, path, &mut self.ideal_cursor_column)?;
                        if !outcome.get_message_if_ok().is_empty() { return Ok(outcome); }
                    }
                    Page::AddLogic(page) => {
                        let outcome = add_logic::event::handle_add_logic_event(key_event, None, config, app_state, page, self.grpc_client.clone(), self.save_logic_result_sender.clone())?;
                        if !outcome.get_message_if_ok().is_empty() { return Ok(outcome); }
                    }
                    Page::AddTable(page) => {
                        let outcome = add_table::event::handle_add_table_event(key_event, None, config, app_state, page, self.grpc_client.clone(), self.save_table_result_sender.clone())?;
                        if !outcome.get_message_if_ok().is_empty() { return Ok(outcome); }
                    }
                    Page::Admin(_) => {
                        if admin::event::handle_admin_event(key_event, config, app_state, buffer_state, router, &mut self.command_message)? {
                            return Ok(EventOutcome::Ok(self.command_message.clone()));
                        }
                    }
                    _ => {}
                }
            }
        } else if let Event::Resize(_, _) = event {
            return Ok(EventOutcome::Ok("Resized".to_string()));
        }

        self.edit_mode_cooldown = false;
        Ok(EventOutcome::Ok(self.command_message.clone()))
    }

    fn is_processed_command(&self, command: &str) -> bool {
        matches!(command, "w" | "q" | "q!" | "wq" | "r" | "ff")
    }

    async fn handle_core_action(
        &mut self,
        action: &str,
        auth_state: &mut AuthState,
        terminal: &mut TerminalCore,
        app_state: &mut AppState,
        router: &mut Router,
    ) -> Result<EventOutcome> {
        match action {
            "save" => {
                if let Page::Login(login_state) = &mut router.current {
                    let message = login::logic::save(
                        auth_state,
                        login_state,
                        &mut self.auth_client,
                        app_state,
                    )
                        .await?;
                    Ok(EventOutcome::Ok(message))
                } else {
                    if let Page::Form(path) = &router.current {
                        forms::event::save_form(app_state, path, &mut self.grpc_client).await
                    } else {
                        Ok(EventOutcome::Ok("Nothing to save".to_string()))
                    }
                }
            }
            "force_quit" => {
                if let Page::Form(path) = &router.current {
                    if let Some(editor) = app_state.editor_for_path(path) {
                        editor.cleanup_cursor()?;
                    }
                }
                terminal.cleanup()?;
                Ok(EventOutcome::Exit(
                    "Force exiting without saving.".to_string(),
                ))
            }
            "save_and_quit" => {
                let message = if let Page::Login(login_state) = &mut router.current {
                    login::logic::save(
                        auth_state,
                        login_state,
                        &mut self.auth_client,
                        app_state,
                    )
                        .await?
                } else if let Page::Form(path) = &router.current {
                    let save_result = forms::event::save_form(app_state, path, &mut self.grpc_client).await?;
                    match save_result {
                        EventOutcome::DataSaved(_, msg) => msg,
                        EventOutcome::Ok(msg) => msg,
                        _ => "Saved".to_string(),
                    }
                } else {
                    "No changes to save.".to_string()
                };

                if let Page::Form(path) = &router.current {
                    if let Some(editor) = app_state.editor_for_path(path) {
                        editor.cleanup_cursor()?;
                    }
                }
                terminal.cleanup()?;
                Ok(EventOutcome::Exit(format!(
                            "{}. Exiting application.",
                            message
                )))
            }
            "revert" => {
                let message = if let Page::Login(login_state) = &mut router.current {
                    login::logic::revert(login_state, app_state).await
                } else if let Page::Register(register_state) = &mut router.current {
                    register::revert(
                        register_state,
                        app_state,
                    )
                        .await
                } else {
                    if let Page::Form(path) = &router.current {
                        return forms::event::revert_form(app_state, path, &mut self.grpc_client).await;
                    } else {
                        "Nothing to revert".to_string()
                    }
                };
                Ok(EventOutcome::Ok(message))
            }
            _ => Ok(EventOutcome::Ok(format!(
                "Core action not handled: {}",
                action
            ))),
        }
    }

    fn is_mode_transition_action(action: &str) -> bool {
        matches!(action,
            "exit" |
            "exit_edit_mode" |
            "enter_edit_mode_before" |
            "enter_edit_mode_after" |
            "enter_command_mode" |
            "exit_command_mode" |
            "enter_highlight_mode" |
            "enter_highlight_mode_linewise" |
            "exit_highlight_mode" |
            "save" |
            "quit" |
            "Force_quit" |
            "save_and_quit" |
            "revert" |
            "enter_decider" |
            "trigger_autocomplete" |
            "suggestion_up" |
            "suggestion_down" |
            "previous_entry" |
            "next_entry" |
            "toggle_sidebar" |
            "toggle_buffer_list" |
            "next_buffer" |
            "previous_buffer" |
            "close_buffer" |
            "open_search" |
            "find_file_palette_toggle"
        )
    }

    fn set_focus_outside(&mut self, router: &mut Router, outside: bool) {
        match &mut router.current {
            Page::Login(state) => state.focus_outside_canvas = outside,
            Page::Register(state) => state.focus_outside_canvas = outside,
            Page::Intro(state) => state.focus_outside_canvas = outside,
            Page::Admin(state) => state.focus_outside_canvas = outside,
            Page::AddLogic(state) => state.focus_outside_canvas = outside,
            Page::AddTable(state) => state.focus_outside_canvas = outside,
            _ => {}
        }
    }

    fn set_focused_button(&mut self, router: &mut Router, index: usize) {
        match &mut router.current {
            Page::Login(state) => state.focused_button_index = index,
            Page::Register(state) => state.focused_button_index = index,
            Page::Intro(state) => state.focused_button_index = index,
            Page::Admin(state) => state.focused_button_index = index,
            Page::AddLogic(state) => state.focused_button_index = index,
            Page::AddTable(state) => state.focused_button_index = index,
            _ => {}
        }
    }

    fn is_focus_outside(&self, router: &Router) -> bool {
        match &router.current {
            Page::Login(state) => state.focus_outside_canvas,
            Page::Register(state) => state.focus_outside_canvas,
            Page::Intro(state) => state.focus_outside_canvas,
            Page::Admin(state) => state.focus_outside_canvas,
            Page::AddLogic(state) => state.focus_outside_canvas,
            Page::AddTable(state) => state.focus_outside_canvas,
            _ => false,
        }
    }

    fn focused_button(&self, router: &Router) -> usize {
        match &router.current {
            Page::Login(state) => state.focused_button_index,
            Page::Register(state) => state.focused_button_index,
            Page::Intro(state) => state.focused_button_index,
            Page::Admin(state) => state.focused_button_index,
            Page::AddLogic(state) => state.focused_button_index,
            Page::AddTable(state) => state.focused_button_index,
            _ => 0,
        }
    }

    async fn execute_command(
        &mut self,
        key_event: crossterm::event::KeyEvent,
        config: &Config,
        terminal: &mut TerminalCore,
        command_handler: &mut CommandHandler,
        app_state: &mut AppState,
        router: &mut Router,
    ) -> Result<EventOutcome> {
        let (mut current_position, total_count) = if let Page::Form(path) = &router.current {
            if let Some(fs) = app_state.form_state_for_path_ref(path) {
                (fs.current_position, fs.total_count)
            } else {
                (1, 0)
            }
        } else {
            (1, 0)
        };

        let outcome = command_mode::handle_command_event(
            key_event,
            config,
            app_state,
            router,
            &mut self.command_input,
            &mut self.command_message,
            &mut self.grpc_client,
            command_handler,
            terminal,
            &mut current_position,
            total_count,
        )
        .await?;

        if let Page::Form(path) = &router.current {
            if let Some(fs) = app_state.form_state_for_path(path) {
                fs.current_position = current_position;
            }
        }

        self.command_mode = false;
        let new_mode = ModeManager::derive_mode(app_state, self, router);
        app_state.update_mode(new_mode);
        Ok(outcome)
    }

    #[allow(clippy::too_many_arguments)]
    async fn handle_app_action(
        &mut self,
        action: AppAction,
        key_event: crossterm::event::KeyEvent,
        config: &Config,
        terminal: &mut TerminalCore,
        command_handler: &mut CommandHandler,
        auth_state: &mut AuthState,
        buffer_state: &mut BufferState,
        app_state: &mut AppState,
        router: &mut Router,
    ) -> Result<Option<EventOutcome>> {
        match action {
            AppAction::ToggleSidebar => {
                app_state.ui.show_sidebar = !app_state.ui.show_sidebar;
                let message = format!(
                    "Sidebar {}",
                    if app_state.ui.show_sidebar {
                        "shown"
                    } else {
                        "hidden"
                    }
                );
                Ok(Some(EventOutcome::Ok(message)))
            }
            AppAction::ToggleBufferList => {
                app_state.ui.show_buffer_list = !app_state.ui.show_buffer_list;
                let message = format!(
                    "Buffer {}",
                    if app_state.ui.show_buffer_list {
                        "shown"
                    } else {
                        "hidden"
                    }
                );
                Ok(Some(EventOutcome::Ok(message)))
            }
            AppAction::Buffer(BufferAction::Next) => {
                if switch_buffer(buffer_state, true) {
                    return Ok(Some(EventOutcome::Ok(
                        "Switched to next buffer".to_string(),
                    )));
                }
                Ok(Some(EventOutcome::Ok(String::new())))
            }
            AppAction::Buffer(BufferAction::Previous) => {
                if switch_buffer(buffer_state, false) {
                    return Ok(Some(EventOutcome::Ok(
                        "Switched to previous buffer".to_string(),
                    )));
                }
                Ok(Some(EventOutcome::Ok(String::new())))
            }
            AppAction::Buffer(BufferAction::Close) => {
                let current_table_name = app_state.current_view_table_name.as_deref();
                let message = buffer_state
                    .close_buffer_with_intro_fallback(current_table_name);
                Ok(Some(EventOutcome::Ok(message)))
            }
            AppAction::OpenSearch => {
                if let Page::Form(_) = &router.current {
                    if let Some(table_name) = app_state.current_view_table_name.clone() {
                        app_state.ui.show_search_palette = true;
                        app_state.search_state = Some(SearchState::new(table_name));
                        self.set_focus_outside(router, true);
                        return Ok(Some(EventOutcome::Ok(
                            "Search palette opened".to_string(),
                        )));
                    }
                }
                Ok(Some(EventOutcome::Ok(String::new())))
            }
            AppAction::FindFilePaletteToggle => {
                if matches!(&router.current, Page::Form(_) | Page::Intro(_)) {
                    let mut all_table_paths: Vec<String> = app_state
                        .profile_tree
                        .profiles
                        .iter()
                        .flat_map(|profile| {
                            profile.tables.iter().map(move |table| {
                                format!("{}/{}", profile.name, table.name)
                            })
                        })
                        .collect();
                    all_table_paths.sort();

                    self.navigation_state.activate_find_file(all_table_paths);
                    self.command_mode = false;
                    self.command_input.clear();
                    self.command_message.clear();
                    return Ok(Some(EventOutcome::Ok(
                        "Table selection palette activated".to_string(),
                    )));
                }
                Ok(Some(EventOutcome::Ok(String::new())))
            }
            AppAction::EnterCommandMode => {
                if !self.is_in_form_edit_mode(router, app_state)
                    && !self.command_mode
                        && !app_state.ui.show_search_palette
                        && !self.navigation_state.active
                {
                    self.command_mode = true;
                    self.command_input.clear();
                    self.command_message.clear();

                    // Keep focus outside so canvas won't consume keystrokes
                    self.set_focus_outside(router, true);
                }
                Ok(Some(EventOutcome::Ok(String::new())))
            }
            AppAction::ExitCommandMode => {
                self.command_input.clear();
                self.command_message.clear();
                self.command_mode = false;
                if let Page::Form(path) = &router.current {
                    if let Some(editor) = app_state.editor_for_path(path) {
                        editor.set_mode(CanvasMode::ReadOnly);
                    }
                }
                Ok(Some(EventOutcome::Ok(
                    "Exited command mode".to_string(),
                )))
            }
            AppAction::CommandExecute => {
                // Execute using the actual configured key that triggered the action
                let out = self
                    .execute_command(
                        key_event,
                        config,
                        terminal,
                        command_handler,
                        app_state,
                        router,
                    ).await?;
                if let EventOutcome::CommandFindFilePalette = out {
                    return Ok(Some(self.activate_palette(app_state, router)));
                }
                Ok(Some(out))
            }
            AppAction::CommandBackspace => {
                self.command_input.pop();
                Ok(Some(EventOutcome::Ok(String::new())))
            }
            AppAction::Core(core) => {
                let s = match core {
                    CoreAction::Save => "save",
                    CoreAction::ForceQuit => "force_quit",
                    CoreAction::SaveAndQuit => "save_and_quit",
                    CoreAction::Revert => "revert",
                };
                let out = self
                    .handle_core_action(s, auth_state, terminal, app_state, router)
                    .await?;
                Ok(Some(out))
            }
            AppAction::Navigate(_ma) => {
                // Movement is still handled by page/nav code paths that
                // follow after PassThrough. We return None here to keep flow.
                Ok(None)
            }
        }
    }

    fn is_in_form_edit_mode(&self, router: &Router, app_state: &AppState) -> bool {
        if let Page::Form(path) = &router.current {
            if let Some(editor) = app_state.editor_for_path_ref(path) {
                return editor.mode() == CanvasMode::Edit;
            }
        }
        false
    }

    fn activate_palette(&mut self, app_state: &mut AppState, router: &Router) -> EventOutcome {
        let mut all_table_paths: Vec<String> = app_state
            .profile_tree
            .profiles
            .iter()
            .flat_map(|profile| {
                profile.tables.iter().map(move |table| {
                    format!("{}/{}", profile.name, table.name)
                })
            })
            .collect();
        all_table_paths.sort();

        self.navigation_state.activate_find_file(all_table_paths);
        self.command_mode = false;
        self.command_input.clear();
        self.command_message.clear();

        EventOutcome::Ok("Table selection palette activated".to_string())
    }
}

// ------------------------------------------------------------
// TEMPORARY STUBS FOR SYSTEM REBUILD
// These definitions silence missing module errors for
// InputDispatcher and ActionContext until the new
// ActionDecider system is reconstructed.
// REMOVE after the new Action Dispatcher layer is integrated.
// ------------------------------------------------------------

#[allow(dead_code)]
pub struct InputDispatcher;

#[allow(dead_code)]
impl InputDispatcher {
    pub fn new() -> Self {
        Self
    }

    // dummy async response handler to silence compiler errors
    pub async fn handle_response(
        &mut self,
        _response: crate::input_pipeline::response::PipelineResponse,
        _ctx: &mut ActionContext<'_>,
    ) -> anyhow::Result<Option<EventOutcome>> {
        Ok(None)
    }
}

#[allow(dead_code)]
pub struct ActionContext<'a> {
    pub app_state: &'a mut crate::state::app::state::AppState,
    pub router: &'a mut crate::pages::Router,
    pub buffer_state: &'a mut crate::buffer::BufferState,
    pub auth_state: &'a mut crate::state::pages::auth::AuthState,
    pub terminal: &'a mut crate::tui::terminal::core::TerminalCore,
    pub grpc_client: &'a mut crate::services::grpc_client::GrpcClient,
    pub auth_client: &'a mut crate::services::auth::AuthClient,
}
