use tui_pages::PaneId;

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
