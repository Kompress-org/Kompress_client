// src/buffer/state/buffer.rs

use crate::editor_instance::EditorInstanceId;
use crate::pages::preview::PreviewTarget;
use crate::state::pages::auth::{UserRole, normalize_view_for_role};
use common::proto::komp_ac::document_data::{SourceRecord, TypstTemplateVersion};
use tui_pages::{PaneId, PaneSession, PaneSplit, WorkspaceState as TuiWorkspaceState};

type WorkspacePane = PaneSession<AppView, Option<EditorInstanceId>>;
type WorkspaceState = TuiWorkspaceState<AppView, Option<EditorInstanceId>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintContext {
    pub path: String,
    pub profile_name: String,
    pub table_name: String,
    pub row_id: i64,
    pub position: u64,
    pub enabled_typst_templates: Vec<TypstTemplateVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintPreviewData {
    pub context: Option<PrintContext>,
    pub document_run_id: i64,
    pub schema_id: Option<i64>,
    pub version_number: i32,
    pub source_records: Vec<SourceRecord>,
    pub template_name: Option<String>,
    pub template_kind: Option<String>,
    pub template_path: Option<String>,
    pub data_json: String,
    pub rendered_output: String,
    pub output_path: Option<String>,
    pub archive_entries: Vec<DocumentArchiveEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentArchiveEntry {
    pub snapshot_id: i64,
    pub document_run_id: i64,
    pub schema_id: Option<i64>,
    pub version_number: i32,
    pub source_records: Vec<SourceRecord>,
    pub template_name: Option<String>,
    pub template_kind: Option<String>,
    pub template_path: Option<String>,
    pub data_json: String,
    pub change_kind: String,
    pub updated_at: String,
}

impl PrintPreviewData {
    pub fn empty() -> Self {
        Self {
            context: None,
            document_run_id: 0,
            schema_id: None,
            version_number: 0,
            source_records: Vec::new(),
            template_name: None,
            template_kind: None,
            template_path: None,
            data_json: "{}".to_string(),
            rendered_output: String::new(),
            output_path: None,
            archive_entries: Vec::new(),
        }
    }

    pub fn document_archive(entries: Vec<DocumentArchiveEntry>) -> Self {
        Self {
            archive_entries: entries,
            ..Self::empty()
        }
    }

    pub fn is_documents_index(&self) -> bool {
        self.document_run_id == 0
            && self.context.is_none()
            && self.template_name.is_none()
            && self.rendered_output.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppView {
    Intro,
    Auth,
    Login,
    Register,
    ChangePassword,
    ResetPassword,
    Admin,
    NonAdmin,
    Print {
        context: Option<PrintContext>,
    },
    PrintPreview {
        data: PrintPreviewData,
    },
    AddValidation {
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    },
    AddValidationSet {
        profile_name: String,
    },
    AddValidationRule {
        profile_name: String,
        set_local: bool,
        return_to_set: bool,
    },
    AddValidationRulePicker {
        profile_name: String,
    },
    AddTable {
        profile_name: String,
    },
    AddLogic {
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    },
    Import {
        profile_name: String,
        table_name: String,
    },
    Export {
        profile_name: String,
        table_name: String,
    },
    Form(String),
    FormBuffer {
        path: String,
        key: usize,
    },
    Preview {
        target: PreviewTarget,
    },
    Scratch,
}

impl AppView {
    pub fn form_path(&self) -> Option<&str> {
        match self {
            AppView::Form(path) | AppView::FormBuffer { path, .. } => Some(path),
            _ => None,
        }
    }

    pub fn print_preview_document_run_id(&self) -> Option<i64> {
        match self {
            AppView::PrintPreview { data } if data.document_run_id != 0 => {
                Some(data.document_run_id)
            }
            _ => None,
        }
    }

    pub fn is_form(&self) -> bool {
        self.form_path().is_some()
    }

    pub fn is_preview(&self) -> bool {
        matches!(self, AppView::Preview { .. })
    }

    /// Returns the display name for the view.
    /// For Form, pass the current table name to get dynamic naming.
    pub fn display_name(&self) -> &str {
        match self {
            AppView::Intro => "Intro",
            AppView::Auth => "Auth",
            AppView::Login => "Login",
            AppView::Register => "Register",
            AppView::ChangePassword => "Change Password",
            AppView::ResetPassword => "Reset Password",
            AppView::Admin => "Admin_Panel",
            AppView::NonAdmin => "NonAdmin_Panel",
            AppView::Print { .. } => "Print",
            AppView::PrintPreview { .. } => "Documents",
            AppView::AddValidation { .. } => "Add_Validation",
            AppView::AddValidationSet { .. } => "Add_Rules",
            AppView::AddValidationRule { .. } => "Add_Rule",
            AppView::AddValidationRulePicker { .. } => "Add_Rule",
            AppView::AddTable { .. } => "Add_Table",
            AppView::AddLogic { .. } => "Add_Logic",
            AppView::Import { .. } => "Import",
            AppView::Export { .. } => "Export",
            AppView::Form(_) | AppView::FormBuffer { .. } => "Form",
            AppView::Preview { .. } => "Preview",
            AppView::Scratch => "*scratch*",
        }
    }

    /// Returns the display name with dynamic context (for Form buffers)
    pub fn display_name_with_context(&self, current_table_name: Option<&str>) -> String {
        match self {
            AppView::Form(path) | AppView::FormBuffer { path, .. } => {
                // Derive table name from "profile/table" path
                let table = path.split('/').nth(1).unwrap_or("");
                if !table.is_empty() {
                    table.to_string()
                } else {
                    current_table_name.unwrap_or("Data Form").to_string()
                }
            }
            AppView::Preview { target } => crate::pages::preview::provider(&target.kind)
                .map(|provider| provider.pending_title(target))
                .unwrap_or_else(|| format!("{} preview", target.kind)),
            _ => self.display_name().to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BufferState {
    pub history: Vec<AppView>,
    pub active_index: usize,
    pub workspace: WorkspaceState,
}

#[derive(Debug, Clone)]
pub struct TemporaryPaneReplacement {
    pane_id: PaneId,
    transient_view: AppView,
    displaced: Option<(AppView, Option<EditorInstanceId>)>,
}

impl Default for BufferState {
    fn default() -> Self {
        let initial_view = AppView::Intro;
        Self {
            history: vec![initial_view.clone()],
            active_index: 0,
            workspace: WorkspaceState::new_with_pane_state(initial_view, None),
        }
    }
}

impl BufferState {
    pub fn update_history(&mut self, view: AppView) {
        let existing_pos = self.existing_position_for_view(&view);
        match existing_pos {
            Some(pos) => {
                if !matches!(
                    (&self.history[pos], &view),
                    (AppView::FormBuffer { .. }, AppView::Form(_))
                ) {
                    self.history[pos] = view.clone();
                }
                self.active_index = pos;
            }
            None => {
                self.history.push(view.clone());
                self.active_index = self.history.len() - 1;
            }
        }
        self.sync_active_pane_to_active_buffer();
    }

    fn existing_position_for_view(&self, view: &AppView) -> Option<usize> {
        if self.get_active_view() == Some(view) {
            return Some(self.active_index);
        }

        if let Some(document_run_id) = view.print_preview_document_run_id() {
            if self
                .get_active_view()
                .and_then(AppView::print_preview_document_run_id)
                .is_some_and(|active_document_run_id| active_document_run_id == document_run_id)
            {
                return Some(self.active_index);
            }
        }

        if let Some(path) = view.form_path() {
            if self
                .get_active_view()
                .and_then(AppView::form_path)
                .is_some_and(|active_path| active_path == path)
            {
                return Some(self.active_index);
            }
        }

        self.history
            .iter()
            .position(|candidate| candidate == view)
            .or_else(|| {
                let Some(document_run_id) = view.print_preview_document_run_id() else {
                    return None;
                };
                self.history.iter().rposition(|candidate| {
                    candidate.print_preview_document_run_id() == Some(document_run_id)
                })
            })
            .or_else(|| {
                let Some(path) = view.form_path() else {
                    return None;
                };
                self.history
                    .iter()
                    .rposition(|candidate| candidate.form_path() == Some(path))
            })
    }

    pub fn get_active_view(&self) -> Option<&AppView> {
        self.history.get(self.active_index)
    }

    pub fn is_split(&self) -> bool {
        self.workspace.panes.len() > 1
    }

    pub fn split_direction(&self) -> Option<PaneSplit> {
        self.workspace.split
    }

    pub fn active_pane_index(&self) -> usize {
        self.workspace.active_pane
    }

    pub fn panes(&self) -> &[WorkspacePane] {
        &self.workspace.panes
    }

    pub fn split_active_pane(&mut self, split: PaneSplit) -> bool {
        self.ensure_workspace_pane();
        let Some(active_pane) = self.workspace.panes.get(self.workspace.active_pane) else {
            return false;
        };
        let view = active_pane.view.clone();
        let pane_id = PaneId(self.workspace.next_pane_id);
        self.workspace.next_pane_id += 1;
        let editor_instance = match &view {
            AppView::Form(path) | AppView::FormBuffer { path, .. } => {
                Some(EditorInstanceId::for_pane(path.clone(), pane_id))
            }
            _ => None,
        };

        let insert_at = self.workspace.active_pane + 1;
        self.workspace.panes.insert(
            insert_at,
            WorkspacePane {
                pane_id,
                view: view.clone(),
                state: editor_instance,
            },
        );
        self.workspace.active_pane = insert_at;
        self.workspace.split = Some(split);
        self.update_history(view);
        true
    }

    pub fn contains_view(&self, target: &AppView) -> bool {
        self.workspace.panes.iter().any(|pane| &pane.view == target)
    }

    pub fn pane_view(&self, pane_id: PaneId) -> Option<&AppView> {
        self.workspace
            .panes
            .iter()
            .find(|pane| pane.pane_id == pane_id)
            .map(|pane| &pane.view)
    }

    pub fn transient_pane_view(&self, lease: &TemporaryPaneReplacement) -> Option<&AppView> {
        self.pane_view(lease.pane_id)
    }

    pub fn promote_transient_view(&mut self, replacement: &TemporaryPaneReplacement) -> bool {
        let Some(pane_index) = self
            .workspace
            .panes
            .iter()
            .position(|pane| pane.pane_id == replacement.pane_id)
        else {
            return false;
        };
        if self.workspace.panes[pane_index].view != replacement.transient_view {
            return false;
        }

        self.workspace.active_pane = pane_index;
        self.update_history(replacement.transient_view.clone());
        true
    }

    pub fn focus_pane_containing(&mut self, target: &AppView) -> bool {
        let Some(pane_index) = self
            .workspace
            .panes
            .iter()
            .position(|pane| &pane.view == target)
        else {
            return false;
        };
        self.workspace.active_pane = pane_index;
        self.update_history(target.clone());
        true
    }

    pub fn active_pane_view(&self) -> Option<&AppView> {
        self.workspace
            .panes
            .get(self.workspace.active_pane)
            .map(|pane| &pane.view)
    }

    pub fn open_transient_view(
        &mut self,
        view: AppView,
        split: PaneSplit,
    ) -> TemporaryPaneReplacement {
        self.ensure_workspace_pane();
        let active_pane = self.workspace.active_pane;
        if let Some(pane) = self
            .workspace
            .panes
            .iter_mut()
            .enumerate()
            .find(|(index, _)| *index != active_pane)
            .map(|(_, pane)| pane)
        {
            let displaced_view = std::mem::replace(&mut pane.view, view.clone());
            let displaced_state = pane.state.take();
            return TemporaryPaneReplacement {
                pane_id: pane.pane_id,
                transient_view: view,
                displaced: Some((displaced_view, displaced_state)),
            };
        }

        let source_index = self.workspace.active_pane;
        let pane_id = PaneId(self.workspace.next_pane_id);
        self.workspace.next_pane_id += 1;
        self.workspace.panes.insert(
            source_index + 1,
            WorkspacePane {
                pane_id,
                view: view.clone(),
                state: None,
            },
        );
        self.workspace.split = Some(split);
        TemporaryPaneReplacement {
            pane_id,
            transient_view: view,
            displaced: None,
        }
    }

    pub fn close_transient_view(&mut self, lease: TemporaryPaneReplacement) -> bool {
        let TemporaryPaneReplacement {
            pane_id,
            transient_view,
            displaced,
        } = lease;
        let Some(pane_index) = self
            .workspace
            .panes
            .iter()
            .position(|pane| pane.pane_id == pane_id)
        else {
            return false;
        };
        if self.workspace.panes[pane_index].view != transient_view {
            return false;
        }

        if let Some((view, state)) = displaced {
            let pane = &mut self.workspace.panes[pane_index];
            pane.view = view;
            pane.state = state;
        } else {
            if self.workspace.panes.len() <= 1 {
                return false;
            }
            self.workspace.panes.remove(pane_index);
            if pane_index < self.workspace.active_pane {
                self.workspace.active_pane -= 1;
            } else if self.workspace.active_pane >= self.workspace.panes.len() {
                self.workspace.active_pane = self.workspace.panes.len().saturating_sub(1);
            }
            if self.workspace.panes.len() == 1 {
                self.workspace.split = None;
            }
        }

        if !self
            .workspace
            .panes
            .iter()
            .any(|pane| pane.view == transient_view)
            && let Some(history_index) = self
                .history
                .iter()
                .position(|view| view == &transient_view)
        {
            self.history.remove(history_index);
            if history_index < self.active_index {
                self.active_index -= 1;
            } else if self.active_index >= self.history.len() {
                self.active_index = self.history.len().saturating_sub(1);
            }
        }
        self.sync_active_history_to_active_pane();
        true
    }

    pub fn close_active_pane(&mut self) -> bool {
        if self.workspace.panes.len() <= 1 {
            return false;
        }

        self.workspace.panes.remove(self.workspace.active_pane);
        if self.workspace.active_pane >= self.workspace.panes.len() {
            self.workspace.active_pane = self.workspace.panes.len().saturating_sub(1);
        }
        if self.workspace.panes.len() == 1 {
            self.workspace.split = None;
        }

        let Some(view) = self
            .workspace
            .panes
            .get(self.workspace.active_pane)
            .map(|pane| pane.view.clone())
        else {
            return false;
        };
        self.update_history(view);
        true
    }

    pub fn focus_next_pane(&mut self) -> bool {
        self.focus_pane(true)
    }

    pub fn focus_previous_pane(&mut self) -> bool {
        self.focus_pane(false)
    }

    pub fn sync_active_pane_to_active_buffer(&mut self) {
        self.ensure_workspace_pane();
        let Some(view) = self.get_active_view().cloned() else {
            return;
        };
        if let Some(pane) = self.workspace.panes.get_mut(self.workspace.active_pane) {
            pane.view = view;
            Self::sync_pane_editor_instance(pane);
        }
    }

    pub fn replace_workspace_view(&mut self, from: &AppView, to: AppView) {
        self.ensure_workspace_pane();
        for pane in &mut self.workspace.panes {
            if &pane.view == from {
                pane.view = to.clone();
                Self::sync_pane_editor_instance(pane);
            }
        }
    }

    pub fn active_editor_instance(&self) -> Option<&EditorInstanceId> {
        self.workspace
            .panes
            .get(self.workspace.active_pane)
            .and_then(|pane| pane.state.as_ref())
    }

    pub fn open_form_buffer(&mut self, path: String) -> (AppView, EditorInstanceId) {
        self.ensure_workspace_pane();
        let key = self.workspace.next_pane_id;
        self.workspace.next_pane_id += 1;
        let pane_id = PaneId(key);
        let view = AppView::FormBuffer {
            path: path.clone(),
            key,
        };
        let editor_instance = EditorInstanceId::for_pane(path, pane_id);
        self.history.push(view.clone());
        self.active_index = self.history.len() - 1;
        if let Some(pane) = self.workspace.panes.get_mut(self.workspace.active_pane) {
            pane.view = view.clone();
            pane.state = Some(editor_instance.clone());
        }
        (view, editor_instance)
    }

    pub fn editor_instance_for_pane<'a>(
        &self,
        pane: &'a WorkspacePane,
    ) -> Option<&'a EditorInstanceId> {
        pane.state.as_ref()
    }

    pub fn sanitize_for_role(&mut self, role: Option<&UserRole>) -> bool {
        let old_history = self.history.clone();
        let old_active_index = self.active_index;
        let old_workspace = self.workspace.clone();
        let active_view = self.get_active_view().cloned().unwrap_or(AppView::Intro);

        let mut sanitized_history = Vec::new();
        for view in &self.history {
            let normalized = normalize_view_for_role(view, role);
            if !sanitized_history.contains(&normalized) {
                sanitized_history.push(normalized);
            }
        }

        if sanitized_history.is_empty() {
            sanitized_history.push(normalize_view_for_role(&AppView::Intro, role));
        }

        let sanitized_active = normalize_view_for_role(&active_view, role);
        let new_active_index = sanitized_history
            .iter()
            .position(|view| view == &sanitized_active)
            .unwrap_or(0);

        self.history = sanitized_history;
        self.active_index = new_active_index;
        for pane in &mut self.workspace.panes {
            pane.view = normalize_view_for_role(&pane.view, role);
            Self::sync_pane_editor_instance(pane);
        }
        self.sync_active_history_to_active_pane();
        self.history != old_history
            || self.active_index != old_active_index
            || self.workspace != old_workspace
    }

    pub fn close_active_buffer(&mut self) -> bool {
        if self.history.is_empty() {
            self.history.push(AppView::Intro);
            self.active_index = 0;
            self.sync_active_pane_to_active_buffer();
            return false;
        }

        let closed_view = self.history.get(self.active_index).cloned();
        let current_index = self.active_index;
        self.history.remove(current_index);

        if self.history.is_empty() {
            self.history.push(AppView::Intro);
            self.active_index = 0;
        } else if self.active_index >= self.history.len() {
            self.active_index = self.history.len() - 1;
        }
        if let (Some(closed_view), Some(replacement)) =
            (closed_view.as_ref(), self.get_active_view().cloned())
        {
            self.replace_workspace_view(closed_view, replacement);
        }
        self.sync_active_pane_to_active_buffer();
        true
    }

    pub fn close_buffer_with_intro_fallback(&mut self, current_table_name: Option<&str>) -> String {
        let current_view_cloned = self.get_active_view().cloned();

        if let Some(AppView::Intro) = current_view_cloned {
            if self.history.len() == 1 {
                self.close_active_buffer();
                return crate::tr!("status-intro-buffer-reset");
            }
        }

        let closed_name = current_view_cloned
            .as_ref()
            .map(|v| v.display_name_with_context(current_table_name))
            .unwrap_or_else(|| crate::tr!("common-unknown"));

        if self.close_active_buffer() {
            if self.history.len() == 1 && matches!(self.history.first(), Some(AppView::Intro)) {
                crate::tr!("status-closed-returned-intro", "name" => closed_name)
            } else {
                crate::tr!("status-closed-buffer", "name" => closed_name)
            }
        } else {
            crate::tr!("status-buffer-close-failed", "name" => closed_name)
        }
    }

    fn ensure_workspace_pane(&mut self) {
        if self.workspace.panes.is_empty() {
            let view = self.get_active_view().cloned().unwrap_or(AppView::Intro);
            let pane_id = PaneId(0);
            let editor_instance = match &view {
                AppView::Form(path) => Some(EditorInstanceId::canonical(path.clone())),
                AppView::FormBuffer { path, key } => {
                    Some(EditorInstanceId::for_pane(path.clone(), PaneId(*key)))
                }
                _ => None,
            };
            self.workspace.panes.push(WorkspacePane {
                pane_id,
                view,
                state: editor_instance,
            });
            self.workspace.active_pane = 0;
            self.workspace.split = None;
        } else if self.workspace.active_pane >= self.workspace.panes.len() {
            self.workspace.active_pane = self.workspace.panes.len().saturating_sub(1);
        }
    }

    fn focus_pane(&mut self, forward: bool) -> bool {
        self.ensure_workspace_pane();
        if self.workspace.panes.len() <= 1 {
            return false;
        }

        let len = self.workspace.panes.len();
        self.workspace.active_pane = if forward {
            (self.workspace.active_pane + 1) % len
        } else {
            (self.workspace.active_pane + len - 1) % len
        };

        let Some(view) = self
            .workspace
            .panes
            .get(self.workspace.active_pane)
            .map(|pane| pane.view.clone())
        else {
            return false;
        };
        self.update_history(view);
        true
    }

    fn sync_active_history_to_active_pane(&mut self) {
        self.ensure_workspace_pane();
        let Some(view) = self
            .workspace
            .panes
            .get(self.workspace.active_pane)
            .map(|pane| pane.view.clone())
        else {
            return;
        };

        if let Some(pos) = self.history.iter().position(|candidate| candidate == &view) {
            self.active_index = pos;
        } else {
            self.history.push(view);
            self.active_index = self.history.len() - 1;
        }
    }

    fn sync_pane_editor_instance(pane: &mut WorkspacePane) {
        match &pane.view {
            AppView::Form(path) => {
                let instance_matches_path = pane
                    .state
                    .as_ref()
                    .map(|instance| instance.path() == path)
                    .unwrap_or(false);
                if !instance_matches_path {
                    pane.state = Some(EditorInstanceId::canonical(path.clone()));
                }
            }
            AppView::FormBuffer { path, key } => {
                let expected = EditorInstanceId::for_pane(path.clone(), PaneId(*key));
                if pane.state.as_ref() != Some(&expected) {
                    pane.state = Some(expected);
                }
            }
            AppView::Print {
                context: Some(context),
            } => {
                let instance_matches_path = pane
                    .state
                    .as_ref()
                    .map(|instance| instance.path() == context.path)
                    .unwrap_or(false);
                if !instance_matches_path {
                    pane.state = Some(EditorInstanceId::canonical(context.path.clone()));
                }
            }
            AppView::PrintPreview {
                data:
                    PrintPreviewData {
                        context: Some(context),
                        ..
                    },
            } => {
                let instance_matches_path = pane
                    .state
                    .as_ref()
                    .map(|instance| instance.path() == context.path)
                    .unwrap_or(false);
                if !instance_matches_path {
                    pane.state = Some(EditorInstanceId::canonical(context.path.clone()));
                }
            }
            _ => {
                pane.state = None;
            }
        }
    }
}
