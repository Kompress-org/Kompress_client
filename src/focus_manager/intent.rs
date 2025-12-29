// src/focus_manager/intent.rs

use crate::focus_manager::FocusTarget;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusIntent {
    /// Navigate to next/prev focusable
    Next,
    Prev,
    
    /// Jump to specific target
    SetFocus(FocusTarget),
    
    /// Page lifecycle
    RegisterPage(Vec<FocusTarget>),
    
    /// Overlay control
    OpenCommandBar,
    CloseCommandBar,
    OpenSearch,
    CloseSearch,
    ShowDialog(Vec<String>),
    HideDialog,
    FindPalette,
    
    /// Escape overlays, return to page
    ClearOverlay,
}
