// src/focus_manager/intent.rs

use crate::dialog::state::DialogData;
use crate::focus_manager::FocusTarget;
use crate::picker::PickerData;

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
    RegisterPageAndEnterSection {
        targets: Vec<FocusTarget>,
        section: usize,
        item_count: usize,
        item: usize,
    },

    /// Dialog with full content
    ShowDialog(DialogData),
    /// Picker overlay with list and preview
    ShowPicker(PickerData),

    /// Dialog with loading state
    ShowLoading {
        title: String,
        message: String,
    },

    /// Update dialog content (for async results)
    UpdateDialog(DialogData),

    /// Escape overlays, return to page
    ClearOverlay,

    /// Exit canvas downward to first button
    ExitCanvasForward,
    /// Exit canvas upward to last button
    ExitCanvasBackward,

    /// Enter a section to navigate within it (e.g., profiles pane)
    EnterSection {
        item_count: usize,
    },
    /// Leave current section, return to top-level navigation
    LeaveSection,
}
