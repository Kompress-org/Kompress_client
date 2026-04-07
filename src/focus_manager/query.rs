// src/focus_manager/query.rs
//! This is for read only focus. Element can request what is currently being focused.

use crate::focus_manager::FocusTarget;

/// Read-only focus state for rendering
#[derive(Debug, Clone)]
pub struct FocusQuery {
    pub current: Option<FocusTarget>,
}

impl FocusQuery {
    pub fn is_focused(&self, target: &FocusTarget) -> bool {
        self.current.as_ref() == Some(target)
    }

    pub fn is_on_canvas(&self) -> bool {
        self.current
            .as_ref()
            .map(|t| t.is_canvas())
            .unwrap_or(false)
    }
}
