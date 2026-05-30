// src/focus_manager/intent.rs

use crate::dialog::state::DialogData;
use crate::focus_manager::{FocusTarget, OverlayKind};
use crate::picker::PickerData;
use super::manager::OverlayPayload;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusModalPayload {
    Dialog(DialogData),
    Picker(PickerData),
}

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

impl FocusIntent {
    pub fn to_tui(&self) -> Option<tui_pages::FocusIntent<OverlayKind, OverlayPayload>> {
        Some(match self {
            FocusIntent::Next => tui_pages::FocusIntent::Next,
            FocusIntent::Prev => tui_pages::FocusIntent::Prev,
            FocusIntent::Set(target) => tui_pages::FocusIntent::Set(target.to_tui()),
            FocusIntent::Open(target) => tui_pages::FocusIntent::Open(target.to_tui()),
            FocusIntent::Close(target) => tui_pages::FocusIntent::Close(target.to_tui()),
            FocusIntent::Toggle(target) => tui_pages::FocusIntent::Toggle(target.to_tui()),
            FocusIntent::RegisterPage(targets) => {
                tui_pages::FocusIntent::RegisterPage(targets.iter().map(FocusTarget::to_tui).collect())
            }
            FocusIntent::RegisterPageAndEnterSection {
                targets,
                section,
                item_count,
                item,
            } => tui_pages::FocusIntent::RegisterPageAndEnterSection {
                targets: targets.iter().map(FocusTarget::to_tui).collect(),
                section: *section,
                item_count: *item_count,
                item: *item,
            },
            FocusIntent::ShowDialog(data) => tui_pages::FocusIntent::ShowModal {
                count: data.buttons.len(),
                data: OverlayPayload::Dialog(data.clone()),
            },
            FocusIntent::ShowPicker(data) => tui_pages::FocusIntent::ShowModal {
                count: data.filtered_len(),
                data: OverlayPayload::Picker(data.clone()),
            },
            FocusIntent::ShowLoading { title, message } => tui_pages::FocusIntent::ShowModal {
                count: 0,
                data: OverlayPayload::Dialog(DialogData::loading(title.clone(), message.clone())),
            },
            FocusIntent::UpdateDialog(data) => tui_pages::FocusIntent::UpdateModal {
                count: data.buttons.len(),
                data: OverlayPayload::Dialog(data.clone()),
            },
            FocusIntent::ClearOverlay => tui_pages::FocusIntent::ClearOverlay,
            FocusIntent::ExitCanvasForward => tui_pages::FocusIntent::ExitCanvasForward,
            FocusIntent::ExitCanvasBackward => tui_pages::FocusIntent::ExitCanvasBackward,
            FocusIntent::EnterSection { item_count } => tui_pages::FocusIntent::EnterSection {
                item_count: *item_count,
            },
            FocusIntent::LeaveSection => tui_pages::FocusIntent::LeaveSection,
        })
    }
}
