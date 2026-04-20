// src/state/app/state.rs

use crate::config::binds::Config;
use crate::dialog::DialogState;
use crate::input_pipeline::response::InputHint;
use crate::pages::admin::AdminState;
use crate::pages::admin_panel::add_logic2::state::AddLogic2State;
use crate::pages::admin_panel::add_table::state::AddTableFormState;
use crate::pages::forms::FormState;
use crate::pages::intro::IntroState;
use crate::pages::login::LoginFormState;
use crate::pages::login::LoginResult;
use crate::pages::register::RegisterFormState;
use crate::pages::register::RegisterResult;
use crate::search::state::SearchState;
use crate::state::pages::auth::AuthState;
use crate::ui::handlers::context::DialogPurpose;
use anyhow::Result;
use canvas::FormEditor;
use common::proto::komp_ac::table_definition::ProfileTreeResponse;
use common::proto::komp_ac::table_structure::TableStructureResponse;
use std::collections::HashMap;
use std::env;
use std::sync::Arc;
#[cfg(feature = "ui-debug")]
use std::time::Instant;
use tokio::sync::mpsc;

pub struct UiState {
    pub show_sidebar: bool,
    pub show_buffer_list: bool,
    pub show_search_palette: bool,
    pub dialog: DialogState,
}

#[cfg(feature = "ui-debug")]
#[derive(Debug, Clone)]
pub struct DebugState {
    pub displayed_message: String,
    pub is_error: bool,
    pub display_start_time: Instant,
}

pub struct InteractionState {
    pub command_input: String,
    pub command_message: String,
    pub input_hints: Vec<InputHint>,
    pub login_result_sender: mpsc::Sender<LoginResult>,
    pub register_result_sender: mpsc::Sender<RegisterResult>,
    pub save_table_result_sender: mpsc::Sender<Result<String>>,
    pub save_logic_result_sender: mpsc::Sender<Result<String>>,
    pub should_exit: bool,
}

pub struct PageRegistry {
    pub intro: IntroState,
    pub login: LoginFormState,
    pub register: RegisterFormState,
    pub admin: AdminState,
    pub add_logic: AddLogic2State,
    pub add_table: AddTableFormState,
    // Forms remain dynamic:
    pub forms: HashMap<String, FormState>,
}

impl PageRegistry {
    pub fn new() -> Self {
        use crate::config::binds::EditorConfig;

        Self {
            intro: IntroState::default(),
            login: LoginFormState::new(),
            register: RegisterFormState::default(),
            admin: AdminState::default(),

            // TODO Initialize with a blank, inert editor config.
            add_logic: AddLogic2State::default(),
            add_table: AddTableFormState::new("default_profile".to_string()),

            forms: HashMap::new(),
        }
    }
}

pub struct AppState {
    pub registry: PageRegistry,
    // Core editor state
    pub current_dir: String,
    pub profile_tree: ProfileTreeResponse,
    pub selected_profile: Option<String>,
    pub current_view_profile_name: Option<String>,
    pub current_view_table_name: Option<String>,

    // NEW: The "Rulebook" cache. We use Arc for efficient sharing.
    pub schema_cache: HashMap<String, Arc<TableStructureResponse>>,

    pub pending_table_structure_fetch: Option<(String, String)>,

    pub search_state: Option<SearchState>,

    // UI preferences
    pub ui: UiState,
    pub interaction: InteractionState,

    // Authentication state
    pub auth_state: AuthState,

    pub form_editor: HashMap<String, FormEditor<FormState>>, // key = "profile/table"
    #[cfg(feature = "ui-debug")]
    pub debug_state: Option<DebugState>,
}

impl AppState {
    pub fn new(
        login_tx: mpsc::Sender<LoginResult>,
        register_tx: mpsc::Sender<RegisterResult>,
        save_table_tx: mpsc::Sender<Result<String>>,
        save_logic_tx: mpsc::Sender<Result<String>>,
    ) -> Result<Self> {
        let current_dir = env::current_dir()?.to_string_lossy().to_string();
        Ok(AppState {
            registry: PageRegistry::new(),
            current_dir,
            profile_tree: ProfileTreeResponse::default(),
            selected_profile: None,
            current_view_profile_name: None,
            current_view_table_name: None,
            schema_cache: HashMap::new(), // NEW: Initialize the cache
            pending_table_structure_fetch: None,
            search_state: None,
            ui: UiState::default(),
            interaction: InteractionState {
                command_input: String::new(),
                command_message: String::new(),
                input_hints: Vec::new(),
                login_result_sender: login_tx,
                register_result_sender: register_tx,
                save_table_result_sender: save_table_tx,
                save_logic_result_sender: save_logic_tx,
                should_exit: false,
            },
            auth_state: AuthState::new(),
            form_editor: HashMap::new(),

            #[cfg(feature = "ui-debug")]
            debug_state: None,
        })
    }

    pub fn set_current_view_table(&mut self, profile_name: String, table_name: String) {
        self.current_view_profile_name = Some(profile_name);
        self.current_view_table_name = Some(table_name);
    }

    /// Returns true if the current view's editor is in Edit mode.
    /// Uses current_view_profile_name/current_view_table_name to build the path.
    pub fn is_canvas_edit_mode(&self) -> bool {
        if let (Some(profile), Some(table)) = (
            self.current_view_profile_name.as_ref(),
            self.current_view_table_name.as_ref(),
        ) {
            let path = format!("{}/{}", profile, table);
            if let Some(editor) = self.form_editor.get(&path) {
                return matches!(editor.mode(), canvas::AppMode::Edit);
            }
        }
        false
    }

    pub fn is_canvas_edit_mode_at(&self, path: &str) -> bool {
        self.form_editor
            .get(path)
            .map(|e| matches!(e.mode(), canvas::AppMode::Edit))
            .unwrap_or(false)
    }

    // Mutable editor accessor
    pub fn editor_for_path(&mut self, path: &str) -> Option<&mut FormEditor<FormState>> {
        self.form_editor.get_mut(path)
    }

    // Mutable FormState accessor
    pub fn form_state_for_path(&mut self, path: &str) -> Option<&mut FormState> {
        self.form_editor
            .get_mut(path)
            .map(|e| e.data_provider_mut())
    }

    // Immutable editor accessor
    pub fn editor_for_path_ref(&self, path: &str) -> Option<&FormEditor<FormState>> {
        self.form_editor.get(path)
    }

    // Immutable FormState accessor
    pub fn form_state_for_path_ref(&self, path: &str) -> Option<&FormState> {
        self.form_editor.get(path).map(|e| e.data_provider())
    }

    pub fn ensure_form_editor<F>(&mut self, path: &str, config: &Config, loader: F)
    where
        F: FnOnce() -> FormState,
    {
        if !self.form_editor.contains_key(path) {
            let mut editor = FormEditor::new(loader());
            self.form_editor.insert(path.to_string(), editor);
        }
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            show_sidebar: false,
            show_buffer_list: true,
            show_search_palette: false,
            dialog: DialogState::default(),
        }
    }
}
