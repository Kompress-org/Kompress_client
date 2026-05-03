// src/buffer/state/buffer.rs

use crate::state::pages::auth::{normalize_view_for_role, UserRole};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PaneId(pub usize);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EditorInstanceId {
    path: String,
    pane_id: Option<PaneId>,
}

impl EditorInstanceId {
    pub fn canonical(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            pane_id: None,
        }
    }

    pub fn for_pane(path: impl Into<String>, pane_id: PaneId) -> Self {
        Self {
            path: path.into(),
            pane_id: Some(pane_id),
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppView {
    Intro,
    Login,
    Register,
    Admin,
    NonAdmin,
    AddValidation {
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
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
    Form(String),
    Scratch,
}

impl AppView {
    /// Returns the display name for the view.
    /// For Form, pass the current table name to get dynamic naming.
    pub fn display_name(&self) -> &str {
        match self {
            AppView::Intro => "Intro",
            AppView::Login => "Login",
            AppView::Register => "Register",
            AppView::Admin => "Admin_Panel",
            AppView::NonAdmin => "NonAdmin_Panel",
            AppView::AddValidation { .. } => "Add_Validation",
            AppView::AddTable { .. } => "Add_Table",
            AppView::AddLogic { .. } => "Add_Logic",
            AppView::Form(_) => "Form",
            AppView::Scratch => "*scratch*",
        }
    }

    /// Returns the display name with dynamic context (for Form buffers)
    pub fn display_name_with_context(&self, current_table_name: Option<&str>) -> String {
        match self {
            AppView::Form(path) => {
                // Derive table name from "profile/table" path
                let table = path.split('/').nth(1).unwrap_or("");
                if !table.is_empty() {
                    table.to_string()
                } else {
                    current_table_name.unwrap_or("Data Form").to_string()
                }
            }
            _ => self.display_name().to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneSession {
    pub pane_id: PaneId,
    pub view: AppView,
    pub editor_instance: Option<EditorInstanceId>,
}

pub type WorkspacePane = PaneSession;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneSplit {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceState {
    pub panes: Vec<PaneSession>,
    pub active_pane: usize,
    pub split: Option<PaneSplit>,
    next_pane_id: usize,
}

impl WorkspaceState {
    fn new(initial_view: AppView) -> Self {
        let pane_id = PaneId(0);
        let editor_instance = match &initial_view {
            AppView::Form(path) => Some(EditorInstanceId::canonical(path.clone())),
            _ => None,
        };
        Self {
            panes: vec![PaneSession {
                pane_id,
                view: initial_view,
                editor_instance,
            }],
            active_pane: 0,
            split: None,
            next_pane_id: 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BufferState {
    pub history: Vec<AppView>,
    pub active_index: usize,
    pub workspace: WorkspaceState,
}

impl Default for BufferState {
    fn default() -> Self {
        let initial_view = AppView::Intro;
        Self {
            history: vec![initial_view.clone()],
            active_index: 0,
            workspace: WorkspaceState::new(initial_view),
        }
    }
}

impl BufferState {
    pub fn update_history(&mut self, view: AppView) {
        let existing_pos = self.history.iter().position(|v| v == &view);
        match existing_pos {
            Some(pos) => self.active_index = pos,
            None => {
                self.history.push(view.clone());
                self.active_index = self.history.len() - 1;
            }
        }
        self.sync_active_pane_to_active_buffer();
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
        let Some(active_pane) = self
            .workspace
            .panes
            .get(self.workspace.active_pane)
        else {
            return false;
        };
        let view = active_pane.view.clone();
        let pane_id = PaneId(self.workspace.next_pane_id);
        self.workspace.next_pane_id += 1;
        let editor_instance = match &view {
            AppView::Form(path) => Some(EditorInstanceId::for_pane(path.clone(), pane_id)),
            _ => None,
        };

        let insert_at = self.workspace.active_pane + 1;
        self.workspace.panes.insert(
            insert_at,
            PaneSession {
                pane_id,
                view: view.clone(),
                editor_instance,
            },
        );
        self.workspace.active_pane = insert_at;
        self.workspace.split = Some(split);
        self.update_history(view);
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
            .and_then(|pane| pane.editor_instance.as_ref())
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
                return "Intro buffer reset".to_string();
            }
        }

        let closed_name = current_view_cloned
            .as_ref()
            .map(|v| v.display_name_with_context(current_table_name))
            .unwrap_or_else(|| "Unknown".to_string());

        if self.close_active_buffer() {
            if self.history.len() == 1 && matches!(self.history.first(), Some(AppView::Intro)) {
                format!("Closed '{}' - returned to Intro", closed_name)
            } else {
                format!("Closed '{}'", closed_name)
            }
        } else {
            format!("Buffer '{}' could not be closed", closed_name)
        }
    }

    fn ensure_workspace_pane(&mut self) {
        if self.workspace.panes.is_empty() {
            let view = self.get_active_view().cloned().unwrap_or(AppView::Intro);
            let pane_id = PaneId(0);
            let editor_instance = match &view {
                AppView::Form(path) => Some(EditorInstanceId::canonical(path.clone())),
                _ => None,
            };
            self.workspace.panes.push(PaneSession {
                pane_id,
                view,
                editor_instance,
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

    fn sync_pane_editor_instance(pane: &mut PaneSession) {
        match &pane.view {
            AppView::Form(path) => {
                let instance_matches_path = pane
                    .editor_instance
                    .as_ref()
                    .map(|instance| instance.path() == path)
                    .unwrap_or(false);
                if !instance_matches_path {
                    pane.editor_instance = Some(EditorInstanceId::canonical(path.clone()));
                }
            }
            _ => {
                pane.editor_instance = None;
            }
        }
    }
}
