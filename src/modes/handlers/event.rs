// src/modes/handlers/event.rs
use crate::config::binds::config::Config;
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
use crate::action_engine::action_decider::handler::{ActionResolution, PageIdentifier};
use crate::action_engine::action_decider::dispatcher::ActionDispatcher;
use crate::action_engine::orchestrator::logic::InputOrchestrator;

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
    pub dispatcher: ActionDispatcher,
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
            dispatcher: ActionDispatcher::new(),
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
        // 1. Handle Overlays (Search) first as priority
        if app_state.ui.show_search_palette {
            if let Event::Key(key_event) = event {
                if let Some(message) = handle_search_palette_event(
                    key_event, app_state, &mut self.grpc_client, self.search_result_sender.clone(),
                ).await? {
                    return Ok(EventOutcome::Ok(message));
                }
                return Ok(EventOutcome::Ok(String::new()));
            }
        }

        // 2. Determine Intent via the new Action Engine
        if let Event::Key(key_event) = event {
            let resolution = InputOrchestrator::determine_intent(
                key_event,
                app_state,
                &mut self.pipeline,
                &self.dispatcher,
                router,
                config,
                self.command_mode,
            );

            // 3. Execute based on Resolution
            match resolution {
                ActionResolution::GlobalLogic(action_id) => {
                    return self.execute_global_action(&action_id, terminal, app_state, buffer_state, router).await;
                }
                ActionResolution::PageLogic { action, .. } => {
                    // Logic that used to be in check_capability/handle_app_action
                    return self.handle_core_action(&action, auth_state, terminal, app_state, router).await;
                }
                ActionResolution::Type(chord) => {
                    if self.command_mode {
                        if let KeyCode::Char(c) = chord.code {
                            self.command_input.push(c);
                        }
                        return Ok(EventOutcome::Ok(String::new()));
                    }
                    // Fall through to page-specific raw handlers for typing
                }
                ActionResolution::Wait(hints) => {
                    // Discovery UI logic would go here
                    return Ok(EventOutcome::Ok(String::new()));
                }
                ActionResolution::Unresolved => {
                    // Fall through to legacy/raw handlers
                }
            }

            // 4. Fallback for raw character input (Canvas/Forms)
            return self.handle_raw_page_input(event, config, app_state, buffer_state, router).await;
        }

        Ok(EventOutcome::Ok(String::new()))
    }

    /// New string-based global executor replacing handle_app_action
    async fn execute_global_action(
        &mut self,
        action: &str,
        terminal: &mut TerminalCore,
        app_state: &mut AppState,
        buffer_state: &mut BufferState,
        router: &mut Router,
    ) -> Result<EventOutcome> {
        match action {
            "toggle_sidebar" => {
                app_state.ui.show_sidebar = !app_state.ui.show_sidebar;
                Ok(EventOutcome::Ok("Sidebar toggled".to_string()))
            }
            "toggle_buffer_list" => {
                app_state.ui.show_buffer_list = !app_state.ui.show_buffer_list;
                Ok(EventOutcome::Ok("Buffer list toggled".to_string()))
            }
            "next_buffer" => {
                switch_buffer(buffer_state, true);
                Ok(EventOutcome::Ok(String::new()))
            }
            "previous_buffer" => {
                switch_buffer(buffer_state, false);
                Ok(EventOutcome::Ok(String::new()))
            }
            "close_buffer" => {
                let msg = buffer_state.close_buffer_with_intro_fallback(app_state.current_view_table_name.as_deref());
                Ok(EventOutcome::Ok(msg))
            }
            "open_search" => {
                if let Page::Form(_) = &router.current {
                    if let Some(table_name) = app_state.current_view_table_name.clone() {
                        app_state.ui.show_search_palette = true;
                        app_state.search_state = Some(SearchState::new(table_name));
                        self.set_focus_outside(router, true);
                    }
                }
                Ok(EventOutcome::Ok(String::new()))
            }
            "find_file_palette_toggle" => {
                return Ok(self.activate_palette(app_state, router));
            }
            "enter_command_mode" => {
                self.command_mode = true;
                self.command_input.clear();
                self.set_focus_outside(router, true);
                Ok(EventOutcome::Ok(String::new()))
            }
            _ => Ok(EventOutcome::Ok(format!("Global action {} not implemented", action))),
        }
    }

    /// Helper to isolate the "messy" page-specific handlers
    async fn handle_raw_page_input(
        &mut self,
        event: Event,
        config: &Config,
        app_state: &mut AppState,
        buffer_state: &mut BufferState,
        router: &mut Router,
    ) -> Result<EventOutcome> {
        if let Event::Key(key_event) = &event {
            match &mut router.current {
                Page::Login(p) => login::event::handle_login_event(event.clone(), app_state, p),
                Page::Register(p) => register::event::handle_register_event(event.clone(), app_state, p),
                Page::Form(path) => forms::event::handle_form_event(event.clone(), app_state, path, &mut self.ideal_cursor_column),
                Page::AddLogic(p) => add_logic::event::handle_add_logic_event(*key_event, None, config, app_state, p, self.grpc_client.clone(), self.save_logic_result_sender.clone()),
                Page::Admin(_) => {
                    admin::event::handle_admin_event(*key_event, config, app_state, buffer_state, router, &mut self.command_message)?;
                    Ok(EventOutcome::Ok(self.command_message.clone()))
                }
                _ => Ok(EventOutcome::Ok(String::new())),
            }
        } else {
            Ok(EventOutcome::Ok(String::new()))
        }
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
                if let Page::Form(path) = &router.current {
                    forms::event::save_form(app_state, path, &mut self.grpc_client)
                        .await
                } else {
                    Ok(EventOutcome::Ok("Nothing to save".to_string()))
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
                let message = if let Page::Form(path) = &router.current {
                    let save_result = forms::event::save_form(
                        app_state,
                        path,
                        &mut self.grpc_client,
                    )
                    .await?;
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
                let message = if let Page::Register(register_state) =
                    &mut router.current
                {
                    register::revert(register_state, app_state).await
                } else if let Page::Form(path) = &router.current {
                    match forms::event::revert_form(
                        app_state,
                        path,
                        &mut self.grpc_client,
                    )
                    .await?
                    {
                        EventOutcome::Ok(m) => m,
                        _ => "Reverted".to_string(),
                    }
                } else {
                    "Nothing to revert".to_string()
                };
                Ok(EventOutcome::Ok(message))
            }
            _ => Ok(EventOutcome::Ok(format!(
                "Core action not handled: {}",
                action
            ))),
        }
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

    fn activate_palette(
        &mut self,
        app_state: &mut AppState,
        router: &Router,
    ) -> EventOutcome {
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
