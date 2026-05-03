use crate::buffer::AppView;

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
    pub next_pane_id: usize,
}

impl WorkspaceState {
    pub fn new(initial_view: AppView) -> Self {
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
