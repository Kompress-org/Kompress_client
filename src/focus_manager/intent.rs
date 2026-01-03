// src/focus_manager/intent.rs

use crate::focus_manager::FocusTarget;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusIntent {
    /// Navigate to next/prev focusable
    Next,
    Prev,

    /// Direct focus control - works for any target
    Set(FocusTarget),
    
    /// Overlay control - uniform API for all overlays
    Open(FocusTarget),
    Close(FocusTarget),
    Toggle(FocusTarget),

    /// Page lifecycle
    RegisterPage(Vec<FocusTarget>),

    /// Dialog-specific (needs button list)
    ShowDialog(Vec<String>),

    /// Escape overlays, return to page
    ClearOverlay,

    /// Exit canvas downward to first button
    ExitCanvasForward,
    /// Exit canvas upward to last button
    ExitCanvasBackward,
}
