// src/state/app/state.rs

use crate::bottom_panel::commands::theme::preview::ThemePreview;
use crate::buffer::PrintPreviewData;
use crate::config::binds::Config;
use crate::config::colors::themes::Theme;
use crate::config::form_navigation::FormNavigationConfig;
use crate::config::storage::{ClientPaths, persist_selected_profile_for_auth};
use crate::editor_instance::EditorInstanceId;
use crate::key_menu::DataMenu;
use crate::pages::add_validation_set::data::AddValidationSetDeleteTarget;
use crate::pages::add_validation_set::data::AddValidationSetState;
use crate::pages::change_password::ChangePasswordResult;
use crate::pages::forms::AsyncFormSaveCompletion;
use crate::pages::forms::FormRuntime;
use crate::pages::forms::FormState;
use crate::pages::forms::grid::FormGridState;
use crate::pages::import_export::import::logic::ImportResult;
use crate::pages::login::LoginResult;
use crate::pages::preview::PreviewRuntime;
use crate::pages::register::RegisterResult;
use crate::state::pages::auth::{AuthState, UserRole};
use crate::table_scope::{TableCatalog, TableScope};
use anyhow::{Context, Result, bail};
use common::carry::{CarryRule, CarryRules, CarryTransfer, MyCarryRules};
use common::proto::komp_ac::carry_rules::{
    ResetMyCarryRulesRequest, SetCarryRulesRequest, SetMyCarryRulesRequest,
};
use common::proto::komp_ac::table_definition::ProfileTreeResponse;
use common::proto::komp_ac::table_structure::TableStructureResponse;
use std::collections::BTreeMap;
use std::collections::{BTreeSet, HashMap};
use std::env;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(feature = "ui-debug")]
use std::time::Instant;
use tokio::sync::mpsc;
use tui_pages::canvas::{FormEditor, TextInputState};
use tui_pages::{CompletionEntry, KeyMenuData, PromptData};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FormDraftKey {
    Position {
        path: String,
        position: u64,
    },
    RecordId {
        path: String,
        id: i64,
    },
    ChildNewEntry {
        path: String,
        parents: Vec<(String, String)>,
    },
}

pub struct UiState {
    pub show_sidebar: bool,
    pub show_buffer_list: bool,
    pub show_system_tables: bool,
}

pub struct CommandBarState {
    prompt: PromptData,
    theme_names: Vec<String>,
}

impl CommandBarState {
    fn with_theme_names(theme_names: Vec<String>) -> Self {
        Self {
            theme_names,
            ..Self::default()
        }
    }

    pub fn text(&self) -> &str {
        self.prompt.text()
    }

    pub fn clear(&mut self) {
        self.prompt.reset();
    }

    pub fn push_char(&mut self, c: char) {
        self.prompt.input_mut().enter_edit_mode();
        let _ = self.prompt.input_mut().insert_char(c);
        self.prompt.input_changed();
    }

    pub fn backspace(&mut self) {
        let _ = self.prompt.input_mut().delete_backward();
        self.prompt.input_changed();
    }

    pub fn input(&self) -> &TextInputState {
        self.prompt.input()
    }

    pub fn input_mut(&mut self) -> &mut TextInputState {
        self.prompt.input_mut()
    }

    pub fn input_changed(&mut self) {
        self.prompt.input_changed();
    }

    pub fn completions(&self) -> &tui_pages::CompletionMenuData {
        self.prompt.completions()
    }

    pub fn is_completion_cycle_active(&self) -> bool {
        self.prompt.is_completion_cycle_active()
    }

    pub fn history_next(&mut self) -> bool {
        self.prompt.history_next()
    }

    pub fn history_previous(&mut self) -> bool {
        self.prompt.history_previous()
    }

    pub fn completion_next(&mut self) -> bool {
        self.prompt.completion_next()
    }

    pub fn completion_previous(&mut self) -> bool {
        self.prompt.completion_previous()
    }

    pub fn handle_interaction_intent(
        &mut self,
        intent: tui_pages::InteractionIntent,
    ) -> tui_pages::RoutingOutcome<tui_pages::PromptEffect> {
        self.prompt.handle_interaction_intent(intent)
    }

    pub fn submit(&mut self) -> String {
        if !self.text().trim().is_empty() {
            if let Some(insert_text) = self
                .completions()
                .selected_entry()
                .map(|entry| entry.insert_text.clone())
            {
                self.prompt.input_mut().set_text(insert_text);
                self.prompt.input_mut().enter_edit_mode();
            }
        }
        self.prompt.submit()
    }

    pub fn theme_names(&self) -> &[String] {
        &self.theme_names
    }

    pub fn set_completions(&mut self, entries: Vec<CompletionEntry>) {
        self.prompt.set_completions(entries);
    }
}

impl Default for CommandBarState {
    fn default() -> Self {
        Self {
            prompt: PromptData::default(),
            theme_names: Vec::new(),
        }
    }
}

fn available_theme_names(client_theme_dir: &Path) -> Vec<String> {
    let mut theme_dirs = vec![client_theme_dir.to_path_buf()];
    if let Ok(config_home) = env::var("XDG_CONFIG_HOME") {
        theme_dirs.push(PathBuf::from(config_home).join("helix").join("themes"));
    } else if let Ok(home) = env::var("HOME") {
        theme_dirs.push(
            PathBuf::from(home)
                .join(".config")
                .join("helix")
                .join("themes"),
        );
    }

    let mut names = BTreeSet::new();
    for theme_dir in theme_dirs {
        let Ok(entries) = fs::read_dir(theme_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("toml") {
                continue;
            }
            if let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) {
                names.insert(name.to_string());
            }
        }
    }
    names.into_iter().collect()
}

#[cfg(feature = "ui-debug")]
#[derive(Debug, Clone)]
pub struct DebugState {
    pub displayed_message: String,
    pub is_error: bool,
    pub display_start_time: Instant,
}

pub struct InteractionState {
    pub command_input: CommandBarState,
    pub command_message: String,
    pub pending_theme_message: Option<String>,
    pub pending_command_message: Option<String>,
    /// Always-available display surface for application-owned data. Push rows
    /// with `data_menu.push(label, value)`; an empty menu stays hidden.
    pub data_menu: DataMenu,
    /// Transient Which-Key-style hints. These visually override `data_menu`.
    pub keybinding_menu: Option<KeyMenuData>,
    pub login_result_sender: mpsc::Sender<LoginResult>,
    pub register_result_sender: mpsc::Sender<RegisterResult>,
    pub change_password_result_sender: mpsc::Sender<ChangePasswordResult>,
    pub save_table_result_sender: mpsc::Sender<Result<String>>,
    pub save_logic_result_sender: mpsc::Sender<Result<String>>,
    pub save_validation_result_sender: mpsc::Sender<Result<String>>,
    pub pending_validation_delete_result: bool,
    pub pending_validation_delete_targets: Vec<AddValidationSetDeleteTarget>,
    pub save_form_result_sender: mpsc::Sender<AsyncFormSaveCompletion>,
    pub import_result_sender: mpsc::Sender<ImportResult>,
    pub should_exit: bool,
}

#[derive(Debug, Clone)]
pub struct PendingFormPickerSelection {
    pub path: String,
    pub target: PendingFormTarget,
}

#[derive(Debug, Clone)]
pub enum PendingFormTarget {
    Record(i64),
    NewEntry,
    PrefilledNewEntry(HashMap<String, String>),
    CarryNewEntry {
        filter: Option<crate::pages::forms::FormFilter>,
        rules: BTreeMap<String, CarryRule>,
        sources: HashMap<String, String>,
    },
}

#[derive(Debug, Clone)]
pub struct PendingMissingAccount {
    pub field_index: usize,
    pub profile_name: String,
    pub account: String,
    pub existing_prefix: String,
    pub currency: String,
}

#[derive(Debug, Clone)]
pub struct PendingFormDelete {
    pub path: String,
    pub record_id: i64,
}

#[derive(Debug, Clone)]
pub struct PendingFormArchive {
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CarryScope {
    Mine,
    Everyone,
}

impl CarryScope {
    pub(crate) fn rules(self, rules: &CarryRules) -> &[CarryTransfer] {
        match self {
            Self::Mine => rules.effective(),
            Self::Everyone => &rules.defaults,
        }
    }
}

pub struct AppState {
    // Core editor state
    pub current_dir: String,
    pub last_export_path: String,
    pub client_paths: ClientPaths,
    pub output_dir: PathBuf,
    pub profile_tree: ProfileTreeResponse,
    pub table_catalog: Option<TableCatalog>,
    pub selected_profile: Option<String>,
    pub current_view_profile_name: Option<String>,
    pub current_view_table_name: Option<String>,

    // NEW: The "Rulebook" cache. We use Arc for efficient sharing.
    pub schema_cache: HashMap<String, Arc<TableStructureResponse>>,

    pub pending_table_structure_fetch: Option<(String, String)>,
    pub pending_validation_fetch: Option<(String, String, String)>,
    pub pending_export_preview_fetch: Option<(String, String)>,
    pub pending_validation_set_draft: Option<AddValidationSetState>,
    pub pending_print_preview: Option<PrintPreviewData>,

    // UI preferences
    pub ui: UiState,
    pub interaction: InteractionState,
    pub form_navigation: FormNavigationConfig,

    // Auth / Theme
    pub server_endpoint: String,
    pub auth_state: AuthState,
    pub theme_manager: tui_pages::ThemeManager,
    pub theme: Theme,
    /// Undo state for the `:theme` live preview.
    pub theme_preview: ThemePreview,

    pub form_editor: HashMap<EditorInstanceId, FormEditor<FormState>>,
    pub form_grids: HashMap<EditorInstanceId, FormGridState>,
    pub form_search: Option<crate::pages::forms::search::FormSearchSession>,
    pub picker_filter_queries: HashMap<String, (crate::pages::forms::FormFilter, i64, u64)>,
    pub carry_picker: Option<crate::pages::forms::carry_picker::CarryPicker>,
    pub(crate) carry_scope: CarryScope,
    pub preview: PreviewRuntime,
    pub posting_templates: crate::pages::posting_templates::state::Runtime,
    pub accounting: crate::pages::accounting::AccountingRuntime,
    pub keybindings: crate::pages::keybindings::KeybindingsReport,
    pub active_editor_instance: Option<EditorInstanceId>,
    pub form_drafts: HashMap<FormDraftKey, FormState>,
    pub forms_runtime: FormRuntime,
    pub pending_form_picker_selection: Option<PendingFormPickerSelection>,
    pub pending_form_delete: Option<PendingFormDelete>,
    pub pending_form_archive: Option<PendingFormArchive>,
    pub pending_post_as_new_path: Option<String>,
    pub pending_versioned_update_path: Option<String>,
    pub pending_missing_account: Option<PendingMissingAccount>,
    #[cfg(feature = "ui-debug")]
    pub debug_state: Option<DebugState>,
}

impl AppState {
    /// The profile to browse, which is the shared one until a profile is
    /// selected. Its name comes from the profile tree, loaded at login.
    pub fn browsing_scope(&self) -> TableScope {
        TableScope::from_selected_profile(
            self.selected_profile.as_deref(),
            &self.profile_tree.shared_profile_name,
        )
    }

    pub fn set_selected_profile(&mut self, profile_name: Option<String>) -> Result<()> {
        self.selected_profile = profile_name.clone();
        self.table_catalog = None;
        persist_selected_profile_for_auth(&self.auth_state, profile_name)
    }

    pub fn set_table_catalog(
        &mut self,
        scope: TableScope,
        tables: Vec<common::proto::komp_ac::table_definition::profile_tree_response::Table>,
    ) {
        self.table_catalog = Some(TableCatalog { scope, tables });
    }

    pub fn new(
        login_tx: mpsc::Sender<LoginResult>,
        register_tx: mpsc::Sender<RegisterResult>,
        change_password_tx: mpsc::Sender<ChangePasswordResult>,
        save_table_tx: mpsc::Sender<Result<String>>,
        save_logic_tx: mpsc::Sender<Result<String>>,
        save_validation_tx: mpsc::Sender<Result<String>>,
        save_form_tx: mpsc::Sender<AsyncFormSaveCompletion>,
        import_tx: mpsc::Sender<ImportResult>,
    ) -> Result<Self> {
        let current_dir = env::current_dir()?.to_string_lossy().to_string();
        let client_paths = ClientPaths::discover()?;
        let output_dir = client_paths.resolve_configured_output_dir(None);
        let last_export_path = output_dir.to_string_lossy().to_string();
        let theme_manager =
            tui_pages::ThemeManager::default_search_paths(client_paths.themes_dir());
        let theme = Theme::from_theme_manager(&theme_manager);
        let theme_names = available_theme_names(&client_paths.themes_dir());
        Ok(AppState {
            current_dir,
            last_export_path,
            client_paths,
            output_dir,
            profile_tree: ProfileTreeResponse::default(),
            table_catalog: None,
            selected_profile: None,
            current_view_profile_name: None,
            current_view_table_name: None,
            schema_cache: HashMap::new(), // NEW: Initialize the cache
            pending_table_structure_fetch: None,
            pending_validation_fetch: None,
            pending_export_preview_fetch: None,
            pending_validation_set_draft: None,
            pending_print_preview: None,
            ui: UiState::default(),
            interaction: InteractionState {
                command_input: CommandBarState::with_theme_names(theme_names),
                command_message: String::new(),
                pending_theme_message: None,
                pending_command_message: None,
                data_menu: DataMenu::default(),
                keybinding_menu: None,
                login_result_sender: login_tx,
                register_result_sender: register_tx,
                change_password_result_sender: change_password_tx,
                save_table_result_sender: save_table_tx,
                save_logic_result_sender: save_logic_tx,
                save_validation_result_sender: save_validation_tx,
                pending_validation_delete_result: false,
                pending_validation_delete_targets: Vec::new(),
                save_form_result_sender: save_form_tx,
                import_result_sender: import_tx,
                should_exit: false,
            },
            form_navigation: FormNavigationConfig::default(),
            server_endpoint: env::var("GRPC_ENDPOINT")
                .unwrap_or_else(|_| komp_app::transport::DEFAULT_GRPC_ENDPOINT.to_string()),
            auth_state: AuthState::new(),
            theme_manager,
            theme,
            theme_preview: ThemePreview::default(),
            form_editor: HashMap::new(),
            form_grids: HashMap::new(),
            form_search: None,
            picker_filter_queries: HashMap::new(),
            carry_picker: None,
            carry_scope: CarryScope::Mine,
            preview: PreviewRuntime::default(),
            posting_templates: Default::default(),
            accounting: crate::pages::accounting::AccountingRuntime::default(),
            keybindings: Default::default(),
            active_editor_instance: None,
            form_drafts: HashMap::new(),
            forms_runtime: FormRuntime::new(),
            pending_form_picker_selection: None,
            pending_form_delete: None,
            pending_form_archive: None,
            pending_post_as_new_path: None,
            pending_versioned_update_path: None,
            pending_missing_account: None,

            #[cfg(feature = "ui-debug")]
            debug_state: None,
        })
    }

    /// Load (or hot-switch) a theme by name or file path.
    ///
    /// Calls `theme_manager.load_ref()` which accepts theme names
    /// (`"catppuccin_mocha"`), filenames (`"catppuccin_mocha.toml"`), or
    /// explicit file paths. The cached client `Theme` is refreshed
    /// atomically after a successful load.
    pub fn load_theme(&mut self, theme_ref: &str) -> Result<()> {
        self.theme_manager.load_ref(theme_ref)?;
        self.theme = Theme::from_theme_manager(&self.theme_manager);
        Ok(())
    }

    pub fn configure_output_directory(&mut self, config: &Config) -> Result<()> {
        self.output_dir = self
            .client_paths
            .prepare_configured_output_dir(config.storage.output_dir.as_deref())?;
        self.last_export_path = self.output_dir.to_string_lossy().to_string();
        Ok(())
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
            if let Some(editor) = self.editor_for_path_ref(&path) {
                return matches!(editor.mode(), tui_pages::canvas::AppMode::Ins);
            }
        }
        false
    }

    pub fn is_canvas_edit_mode_at(&self, path: &str) -> bool {
        self.form_editor
            .get(&self.editor_instance_for_path(path))
            .map(|e| matches!(e.mode(), tui_pages::canvas::AppMode::Ins))
            .unwrap_or(false)
    }

    // Mutable editor accessor
    pub fn editor_for_path(&mut self, path: &str) -> Option<&mut FormEditor<FormState>> {
        let instance = self.editor_instance_for_path(path);
        self.form_editor.get_mut(&instance)
    }

    // Mutable FormState accessor
    pub fn form_state_for_path(&mut self, path: &str) -> Option<&mut FormState> {
        let instance = self.editor_instance_for_path(path);
        self.form_editor
            .get_mut(&instance)
            .map(|e| e.data_provider_mut())
    }

    // Immutable editor accessor
    pub fn editor_for_path_ref(&self, path: &str) -> Option<&FormEditor<FormState>> {
        self.form_editor.get(&self.editor_instance_for_path(path))
    }

    // Immutable FormState accessor
    pub fn form_state_for_path_ref(&self, path: &str) -> Option<&FormState> {
        self.form_editor
            .get(&self.editor_instance_for_path(path))
            .map(|e| e.data_provider())
    }

    pub fn ensure_form_editor<F>(&mut self, path: &str, config: &Config, loader: F)
    where
        F: FnOnce() -> FormState,
    {
        let instance = EditorInstanceId::canonical(path.to_string());
        if !self.form_editor.contains_key(&instance) {
            let _ = config;
            let editor = FormEditor::new(loader());
            self.form_editor.insert(instance, editor);
        }
    }

    pub fn replace_form_editor(&mut self, path: &str, form_state: FormState) {
        let editor = FormEditor::new(form_state);
        self.form_editor
            .insert(EditorInstanceId::canonical(path.to_string()), editor);
    }

    pub fn set_active_editor_instance(&mut self, instance: Option<EditorInstanceId>) {
        self.active_editor_instance = instance;
    }

    pub fn editor_for_instance(
        &mut self,
        instance: &EditorInstanceId,
    ) -> Option<&mut FormEditor<FormState>> {
        self.form_editor.get_mut(instance)
    }

    pub fn editor_for_instance_ref(
        &self,
        instance: &EditorInstanceId,
    ) -> Option<&FormEditor<FormState>> {
        self.form_editor.get(instance)
    }

    pub fn clear_form_editor_diagnostics(&mut self, instance: &EditorInstanceId) {
        let Some(editor) = self.form_editor.get_mut(instance) else {
            return;
        };

        #[cfg(feature = "validation")]
        {
            editor.clear_validation_results();
            editor.clear_all_external_validation();
        }
        #[cfg(feature = "validation-diagnostics")]
        editor.clear_all_reported_diagnostics();
    }

    pub fn form_state_for_instance_ref(&self, instance: &EditorInstanceId) -> Option<&FormState> {
        self.form_editor.get(instance).map(|e| e.data_provider())
    }

    pub fn form_grid_for_path(&mut self, path: &str) -> Option<&mut FormGridState> {
        let instance = self.editor_instance_for_path(path);
        self.form_grids.get_mut(&instance)
    }

    pub fn form_grid_for_path_ref(&self, path: &str) -> Option<&FormGridState> {
        self.form_grids.get(&self.editor_instance_for_path(path))
    }

    pub fn form_grid_for_instance_ref(
        &self,
        instance: &EditorInstanceId,
    ) -> Option<&FormGridState> {
        self.form_grids.get(instance)
    }

    pub fn sync_form_grid_input(&mut self, path: &str) {
        if let Some(grid) = self.form_grid_for_path(path) {
            grid.sync_cell_input();
        }
    }

    pub fn toggle_form_grid(
        &mut self,
        path: &str,
        grpc: &mut crate::services::grpc_client::GrpcClient,
    ) -> Result<bool> {
        let instance = self.editor_instance_for_path(path);
        if let Some(mut grid) = self.form_grids.remove(&instance) {
            grid.sync_cell_input();
            let selected_field = grid.selected_field_index();
            let Some((record_id, edits)) = grid.selected_row_edits() else {
                return Ok(false);
            };
            let result = {
                let editor = self
                    .form_editor
                    .get_mut(&instance)
                    .context("Form editor is not loaded")?;
                tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(async {
                        crate::services::ui_service::UiService::load_table_data_by_record_id(
                            grpc,
                            editor.data_provider_mut(),
                            record_id,
                        )
                        .await?;
                        let form = editor.data_provider_mut();
                        for (field_index, _) in &edits {
                            crate::pages::forms::scripts::clear_dependent_script_fields(form, *field_index);
                        }
                        for (field_index, value) in edits {
                            form.set_field_value_with_mode(field_index, value, true);
                            crate::pages::forms::scripts::mark_script_override(form, field_index);
                        }
                        crate::pages::forms::logic::hydrate_link_display(
                            grpc,
                            editor.data_provider_mut(),
                        )
                        .await;
                        crate::pages::forms::runtime::refresh_computed_form(grpc, editor, true)
                            .await?;
                        Ok::<(), anyhow::Error>(())
                    })
                })
            };
            if let Err(error) = result {
                self.form_grids.insert(instance, grid);
                return Err(error.context("Failed to transfer the selected grid row to the form"));
            }
            self.clear_form_editor_diagnostics(&instance);
            if let (Some(editor), Some(selected_field)) =
                (self.form_editor.get_mut(&instance), selected_field)
            {
                let _ = tui_pages::canvas::place_form_cursor(
                    editor,
                    selected_field,
                    tui_pages::canvas::CursorColumnPlacement::Start,
                );
            }
            return Ok(false);
        }
        let selected_field = self
            .form_editor
            .get(&instance)
            .map(|editor| editor.current_field())
            .unwrap_or_default();
        let form = self
            .form_state_for_instance_ref(&instance)
            .context("Form state is not loaded")?;
        if form.has_unsaved_changes {
            bail!("Save or revert the current form changes before opening the grid");
        }
        let grid = crate::pages::forms::grid::load_form_grid(grpc, form, selected_field)?;
        self.form_grids.insert(instance, grid);
        Ok(true)
    }

    pub(crate) fn draft_keys_for_form(path: &str, form_state: &FormState) -> Vec<FormDraftKey> {
        if let Some(filter) = &form_state.active_filter {
            if form_state.id > 0 {
                return vec![FormDraftKey::RecordId {
                    path: path.to_string(),
                    id: form_state.id,
                }];
            }
            if !filter.locked_values.is_empty() {
                let mut parents = filter
                    .locked_values
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect::<Vec<_>>();
                parents.sort_unstable();
                return vec![FormDraftKey::ChildNewEntry {
                    path: path.to_string(),
                    parents,
                }];
            }
        }
        let mut keys = vec![FormDraftKey::Position {
            path: path.to_string(),
            position: form_state.current_position,
        }];
        if form_state.id > 0 {
            keys.push(FormDraftKey::RecordId {
                path: path.to_string(),
                id: form_state.id,
            });
        }
        keys
    }

    pub fn cache_form_draft_for_path(&mut self, path: &str) {
        if self
            .form_state_for_path_ref(path)
            .is_some_and(|form| form.is_search)
        {
            return;
        }
        let Some((keys, draft, has_unsaved_changes)) =
            self.form_state_for_path_ref(path).map(|form_state| {
                let mut draft = form_state.clone();
                draft.recompute_unsaved_changes();
                let has_unsaved_changes = draft.has_unsaved_changes();
                (
                    Self::draft_keys_for_form(path, form_state),
                    draft,
                    has_unsaved_changes,
                )
            })
        else {
            return;
        };

        if has_unsaved_changes {
            for key in keys {
                self.form_drafts.insert(key, draft.clone());
            }
            if let Some(form_state) = self.form_state_for_path(path) {
                form_state.has_unsaved_changes = false;
            }
        } else {
            for key in keys {
                self.form_drafts.remove(&key);
            }
        }
    }

    pub(crate) fn can_edit_carry_defaults(&self) -> bool {
        self.auth_state.role == Some(UserRole::Superadmin)
    }

    pub(crate) fn carry_edit_scope(&self) -> CarryScope {
        if self.can_edit_carry_defaults() { self.carry_scope } else { CarryScope::Mine }
    }

    pub(crate) async fn save_carry_rules(
        &mut self,
        grpc: &mut crate::services::grpc_client::GrpcClient,
        path: &str,
        scope: CarryScope,
        expected_row_version: i64,
        rules: &[CarryTransfer],
    ) -> Result<(CarryRules, i64)> {
        let form = self.form_state_for_path_ref(path).context("Carry needs a loaded form")?;
        let profile = form.owner_profile.clone();
        let table = form.table_name.clone();
        let mut carry_rules = form.carry_rules.clone();
        let transfers = rules.iter().map(Into::into).collect();
        let row_version = match scope {
            CarryScope::Mine => {
                grpc.set_my_carry_rules(SetMyCarryRulesRequest {
                    profile_name: profile.clone(),
                    table_name: table.clone(),
                    transfers,
                    expected_row_version,
                }).await?;
                carry_rules.mine = Some(MyCarryRules {
                    transfers: rules.to_vec(),
                    seen_defaults: carry_rules.defaults.clone(),
                });
                expected_row_version
            }
            CarryScope::Everyone => {
                anyhow::ensure!(self.can_edit_carry_defaults(), "Only the superadmin can edit carry defaults");
                let response = grpc.set_carry_rules(SetCarryRulesRequest {
                    profile_name: profile.clone(),
                    table_name: table.clone(),
                    transfers,
                    expected_row_version,
                }).await?;
                carry_rules.defaults = rules.to_vec();
                response.row_version
            }
        };
        self.update_carry_forms(&profile, &table, |form| match scope {
            CarryScope::Mine => form.carry_rules.mine.clone_from(&carry_rules.mine),
            CarryScope::Everyone => {
                form.carry_rules.defaults.clone_from(&carry_rules.defaults);
                form.table_row_version = row_version;
            }
        });
        Ok((carry_rules, row_version))
    }

    pub(crate) async fn reset_my_carry_rules(
        &mut self,
        grpc: &mut crate::services::grpc_client::GrpcClient,
        path: &str,
    ) -> Result<()> {
        let form = self.form_state_for_path_ref(path).context("Carry needs a loaded form")?;
        let profile = form.owner_profile.clone();
        let table = form.table_name.clone();
        grpc.reset_my_carry_rules(ResetMyCarryRulesRequest {
            profile_name: profile.clone(),
            table_name: table.clone(),
        }).await?;
        self.update_carry_forms(&profile, &table, |form| form.carry_rules.mine = None);
        Ok(())
    }

    fn update_carry_forms(&mut self, profile: &str, table: &str, update: impl Fn(&mut FormState)) {
        for editor in self.form_editor.values_mut() {
            let form = editor.data_provider_mut();
            if !form.is_search && form.owner_profile == profile && form.table_name == table {
                update(form);
            }
        }
    }

    pub fn apply_form_draft_for_current_row(&mut self, path: &str) -> bool {
        let Some((
            position,
            id,
            total_count,
            active_filter,
            carry_rules,
            table_row_version,
            sticky_values,
            last_row_values,
        )) = self.form_state_for_path_ref(path).map(|form_state| {
            (
                form_state.current_position,
                form_state.id,
                form_state.total_count,
                form_state.active_filter.clone(),
                form_state.carry_rules.clone(),
                form_state.table_row_version,
                form_state.sticky_values.clone(),
                form_state.last_row_values.clone(),
            )
        })
        else {
            return false;
        };

        let Some(form) = self.form_state_for_path_ref(path) else {
            return false;
        };
        let keys = Self::draft_keys_for_form(path, form);
        let draft = keys
            .iter()
            .find_map(|key| self.form_drafts.get(key).filter(|draft| draft.id == id))
            .cloned();

        let Some(draft) = draft else {
            return false;
        };

        if let Some(editor) = self.editor_for_path(path) {
            *editor.data_provider_mut() = draft;
            let form_state = editor.data_provider_mut();
            form_state.current_position = position;
            form_state.total_count = total_count;
            form_state.active_filter = active_filter;
            // The draft is a snapshot of the row, not of how the form behaves:
            // rules edited since it was cached still hold.
            form_state.carry_rules = carry_rules;
            form_state.table_row_version = table_row_version;
            form_state.sticky_values = sticky_values;
            form_state.last_row_values = last_row_values;
            form_state.apply_filter_locked_values();
            true
        } else {
            false
        }
    }

    pub fn clear_form_draft_for_current_row(&mut self, path: &str) {
        let Some(keys) = self
            .form_state_for_path_ref(path)
            .map(|form_state| Self::draft_keys_for_form(path, form_state))
        else {
            return;
        };
        for key in keys {
            self.form_drafts.remove(&key);
        }
    }

    pub fn discard_form_draft_for_current_row(&mut self, path: &str) -> bool {
        let Some((keys, baseline_values)) = self.form_state_for_path_ref(path).map(|form_state| {
            (
                Self::draft_keys_for_form(path, form_state),
                form_state.baseline_values.clone(),
            )
        }) else {
            return false;
        };

        for key in keys {
            self.form_drafts.remove(&key);
        }

        if let Some(form_state) = self.form_state_for_path(path) {
            form_state.values = baseline_values;
            form_state.deactivate_autocomplete();
            form_state.has_unsaved_changes = false;
            true
        } else {
            false
        }
    }

    pub fn clear_form_draft(&mut self, path: &str, position: u64, id: i64) {
        self.form_drafts.remove(&FormDraftKey::Position {
            path: path.to_string(),
            position,
        });
        if id > 0 {
            self.form_drafts.remove(&FormDraftKey::RecordId {
                path: path.to_string(),
                id,
            });
        }
    }

    pub fn has_form_drafts_for_path(&self, path: &str) -> bool {
        self.form_drafts.keys().any(|key| match key {
            FormDraftKey::Position {
                path: draft_path, ..
            }
            | FormDraftKey::RecordId {
                path: draft_path, ..
            }
            | FormDraftKey::ChildNewEntry {
                path: draft_path, ..
            } => draft_path == path,
        })
    }

    pub fn form_draft_positions_for_path(&self, path: &str) -> Vec<u64> {
        let current = self.form_state_for_path_ref(path);
        self.form_drafts
            .iter()
            .filter_map(|(key, draft)| match key {
                FormDraftKey::Position {
                    path: draft_path,
                    position,
                } if draft_path == path
                    && current.is_none_or(|form| form.active_filter == draft.active_filter) =>
                {
                    Some(*position)
                }
                FormDraftKey::ChildNewEntry {
                    path: draft_path, ..
                } if draft_path == path
                    && current.is_some_and(|form| {
                        form.active_filter
                            .as_ref()
                            .map(|filter| &filter.locked_values)
                            == draft
                                .active_filter
                                .as_ref()
                                .map(|filter| &filter.locked_values)
                    }) =>
                {
                    current.map(|form| form.total_count + 1)
                }
                FormDraftKey::RecordId {
                    path: draft_path, ..
                } if draft_path == path
                    && current.is_some_and(|form| {
                        form.active_filter.is_some() && form.active_filter == draft.active_filter
                    }) =>
                {
                    Some(draft.current_position)
                }
                _ => None,
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn clone_form_editor_instance(
        &mut self,
        source: &EditorInstanceId,
        destination: &EditorInstanceId,
    ) -> bool {
        if self.form_editor.contains_key(destination) {
            return true;
        }

        let Some(form_state) = self
            .form_editor
            .get(source)
            .map(|editor| editor.data_provider().clone())
        else {
            return false;
        };

        let mut form_state = form_state;
        form_state.queue_child_reference_counts();
        let mut editor = FormEditor::new(form_state);
        crate::pages::forms::apply_computed_field_registration(&mut editor);
        #[cfg(feature = "validation")]
        {
            let validation_enabled = editor
                .data_provider()
                .field_validations
                .iter()
                .any(Option::is_some);
            editor.set_validation_enabled(validation_enabled);
        }
        self.form_editor.insert(destination.clone(), editor);
        true
    }

    pub fn editor_instance_for_path(&self, path: &str) -> EditorInstanceId {
        self.active_editor_instance_for_path(path)
            .cloned()
            .unwrap_or_else(|| EditorInstanceId::canonical(path.to_string()))
    }

    fn active_editor_instance_for_path(&self, path: &str) -> Option<&EditorInstanceId> {
        let instance = self.active_editor_instance.as_ref()?;
        if instance.path() == path && self.form_editor.contains_key(instance) {
            Some(instance)
        } else {
            None
        }
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            show_sidebar: false,
            show_buffer_list: true,
            show_system_tables: true,
        }
    }
}

#[cfg(test)]
include!("state_tests.rs");
