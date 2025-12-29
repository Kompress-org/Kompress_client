// src/focus_manager/target.rs

/// Every focusable element in the application.
/// When you add a new focusable thing, add it here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FocusTarget {
    // Canvas / Form Fields
    /// A field in a form canvas (index into field list)
    CanvasField(usize),
    // Page UI Elements (buttons, tabs, etc.)
    /// A button or interactive element identified by name
    Button(String),
    // Global / Overlay Elements
    /// Sidebar navigation (future)
    Sidebar,
    /// Command bar input (:command mode)
    CommandBar,
    /// A button in an active dialog
    DialogButton(usize),
    /// Search palette input
    SearchPalette,
    /// Find File palette input
    FindFilePalette,
}

impl FocusTarget {
    /// Returns true if this target is a canvas field
    pub fn is_canvas(&self) -> bool {
        matches!(self, FocusTarget::CanvasField(_))
    }

    /// Returns true if this target is a UI button
    pub fn is_button(&self) -> bool {
        matches!(self, FocusTarget::Button(_))
    }

    /// Returns true if this target is a global/overlay element
    pub fn is_global(&self) -> bool {
        matches!(
            self,
            FocusTarget::Sidebar
                | FocusTarget::CommandBar
                | FocusTarget::DialogButton(_)
                | FocusTarget::SearchPalette
                | FocusTarget::FindFilePalette
        )
    }

    /// Get the mode stack hint for InputPipeline
    pub fn mode_hint(&self) -> &'static str {
        match self {
            FocusTarget::CanvasField(_) => "canvas",
            FocusTarget::Button(_) => "general",
            FocusTarget::Sidebar => "sidebar",
            FocusTarget::CommandBar => "command",
            FocusTarget::DialogButton(_) => "dialog",
            FocusTarget::SearchPalette => "search",
            FocusTarget::FindFilePalette => "find_file",
        }
    }
}
