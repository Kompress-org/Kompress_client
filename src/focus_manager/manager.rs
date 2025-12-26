// src/focus_manager/manager.rs

use super::target::FocusTarget;

/// The single source of truth for what has focus.
/// 
/// # Usage
/// 
/// ```rust
/// // On page load:
/// focus.register_page(vec![
///     FocusTarget::CanvasField(0),
///     FocusTarget::CanvasField(1),
///     FocusTarget::Button("login".into()),
///     FocusTarget::Button("return".into()),
/// ]);
/// 
/// // On render:
/// if focus.is_focused(&FocusTarget::Button("login".into())) {
///     // highlight this button
/// }
/// 
/// // On navigation action:
/// focus.next(); // or focus.prev();
/// ```
#[derive(Debug, Clone)]
pub struct FocusManager {
    /// Ordered list of focusable targets for the current page
    targets: Vec<FocusTarget>,

    /// Current index into targets
    index: usize,

    /// Active overlay (takes priority over page targets)
    overlay: Option<OverlayFocus>,
}

/// Overlays that capture focus away from the page
#[derive(Debug, Clone)]
pub enum OverlayFocus {
    Dialog { buttons: Vec<String>, index: usize },
    CommandBar,
    SearchPalette,
    Sidebar,
}

impl Default for FocusManager {
    fn default() -> Self {
        Self::new()
    }
}

impl FocusManager {
    pub fn new() -> Self {
        Self {
            targets: Vec::new(),
            index: 0,
            overlay: None,
        }
    }

    // ═══════════════════════════════════════════════════════════════════
    // PAGE REGISTRATION
    // ═══════════════════════════════════════════════════════════════════

    /// Called by pages on load/activation to declare their focusable elements.
    /// Clears previous targets and resets index to 0.
    pub fn register_page(&mut self, targets: Vec<FocusTarget>) {
        self.targets = targets;
        self.index = 0;
        // Don't clear overlay - dialog might still be open
    }

    /// Add a single target (useful for dynamic elements)
    pub fn add_target(&mut self, target: FocusTarget) {
        if !self.targets.contains(&target) {
            self.targets.push(target);
        }
    }

    /// Remove a target (useful when element is hidden)
    pub fn remove_target(&mut self, target: &FocusTarget) {
        if let Some(pos) = self.targets.iter().position(|t| t == target) {
            self.targets.remove(pos);
            // Adjust index if needed
            if self.index >= self.targets.len() && !self.targets.is_empty() {
                self.index = self.targets.len() - 1;
            }
        }
    }

    // ═══════════════════════════════════════════════════════════════════
    // QUERY - What has focus?
    // ═══════════════════════════════════════════════════════════════════

    /// Get the currently focused target.
    /// Overlay focus takes priority over page focus.
    pub fn current(&self) -> Option<FocusTarget> {
        // Overlay takes priority
        if let Some(overlay) = &self.overlay {
            return Some(match overlay {
                OverlayFocus::Dialog { index, .. } => FocusTarget::DialogButton(*index),
                OverlayFocus::CommandBar => FocusTarget::CommandBar,
                OverlayFocus::SearchPalette => FocusTarget::SearchPalette,
                OverlayFocus::Sidebar => FocusTarget::Sidebar,
            });
        }

        // Page focus
        self.targets.get(self.index).cloned()
    }

    /// Check if a specific target is focused
    pub fn is_focused(&self, target: &FocusTarget) -> bool {
        self.current().as_ref() == Some(target)
    }

    /// Check if focus is on any canvas field
    pub fn is_on_canvas(&self) -> bool {
        self.current().map(|t| t.is_canvas()).unwrap_or(false)
    }

    /// Check if focus is on any button
    pub fn is_on_button(&self) -> bool {
        self.current().map(|t| t.is_button()).unwrap_or(false)
    }

    /// Check if an overlay is active
    pub fn has_overlay(&self) -> bool {
        self.overlay.is_some()
    }

    /// Get mode hint for InputPipeline
    pub fn mode_hint(&self) -> &'static str {
        self.current()
            .map(|t| t.mode_hint())
            .unwrap_or("general")
    }

    // ═══════════════════════════════════════════════════════════════════
    // NAVIGATION - Move focus
    // ═══════════════════════════════════════════════════════════════════

    /// Move to next focusable target (wraps around)
    pub fn next(&mut self) {
        if let Some(overlay) = &mut self.overlay {
            match overlay {
                OverlayFocus::Dialog { buttons, index } => {
                    if !buttons.is_empty() {
                        *index = (*index + 1) % buttons.len();
                    }
                }
                _ => {}
            }
            return;
        }

        if !self.targets.is_empty() {
            self.index = (self.index + 1) % self.targets.len();
        }
    }

    /// Move to previous focusable target (wraps around)
    pub fn prev(&mut self) {
        if let Some(overlay) = &mut self.overlay {
            match overlay {
                OverlayFocus::Dialog { buttons, index } => {
                    if !buttons.is_empty() {
                        *index = if *index == 0 {
                            buttons.len() - 1
                        } else {
                            *index - 1
                        };
                    }
                }
                _ => {}
            }
            return;
        }

        if !self.targets.is_empty() {
            self.index = if self.index == 0 {
                self.targets.len() - 1
            } else {
                self.index - 1
            };
        }
    }

    /// Jump to a specific target
    pub fn set_focus(&mut self, target: FocusTarget) {
        // Check overlays first
        match &target {
            FocusTarget::CommandBar => {
                self.overlay = Some(OverlayFocus::CommandBar);
                return;
            }
            FocusTarget::SearchPalette => {
                self.overlay = Some(OverlayFocus::SearchPalette);
                return;
            }
            FocusTarget::Sidebar => {
                self.overlay = Some(OverlayFocus::Sidebar);
                return;
            }
            FocusTarget::DialogButton(idx) => {
                if let Some(OverlayFocus::Dialog { index, .. }) = &mut self.overlay {
                    *index = *idx;
                }
                return;
            }
            _ => {}
        }

        // Page target
        if let Some(pos) = self.targets.iter().position(|t| t == &target) {
            self.index = pos;
            self.overlay = None; // Clear overlay when focusing page element
        }
    }

    /// Focus first canvas field (if any)
    pub fn focus_canvas(&mut self) {
        for (i, target) in self.targets.iter().enumerate() {
            if target.is_canvas() {
                self.index = i;
                self.overlay = None;
                return;
            }
        }
    }

    /// Focus first button (if any)
    pub fn focus_buttons(&mut self) {
        for (i, target) in self.targets.iter().enumerate() {
            if target.is_button() {
                self.index = i;
                self.overlay = None;
                return;
            }
        }
    }

    // ═══════════════════════════════════════════════════════════════════
    // OVERLAY MANAGEMENT
    // ═══════════════════════════════════════════════════════════════════

    /// Show a dialog and capture focus
    pub fn show_dialog(&mut self, buttons: Vec<String>) {
        self.overlay = Some(OverlayFocus::Dialog { buttons, index: 0 });
    }

    /// Hide the dialog and return focus to page
    pub fn hide_dialog(&mut self) {
        if matches!(self.overlay, Some(OverlayFocus::Dialog { .. })) {
            self.overlay = None;
        }
    }

    /// Open command bar
    pub fn open_command_bar(&mut self) {
        self.overlay = Some(OverlayFocus::CommandBar);
    }

    /// Close command bar
    pub fn close_command_bar(&mut self) {
        if matches!(self.overlay, Some(OverlayFocus::CommandBar)) {
            self.overlay = None;
        }
    }

    /// Open search palette
    pub fn open_search(&mut self) {
        self.overlay = Some(OverlayFocus::SearchPalette);
    }

    /// Close search palette
    pub fn close_search(&mut self) {
        if matches!(self.overlay, Some(OverlayFocus::SearchPalette)) {
            self.overlay = None;
        }
    }

    /// Toggle sidebar focus
    pub fn toggle_sidebar(&mut self) {
        if matches!(self.overlay, Some(OverlayFocus::Sidebar)) {
            self.overlay = None;
        } else {
            self.overlay = Some(OverlayFocus::Sidebar);
        }
    }

    /// Clear any overlay
    pub fn clear_overlay(&mut self) {
        self.overlay = None;
    }

    // ═══════════════════════════════════════════════════════════════════
    // DEBUG / INSPECTION
    // ═══════════════════════════════════════════════════════════════════

    /// Get all registered targets (for debugging)
    pub fn targets(&self) -> &[FocusTarget] {
        &self.targets
    }

    /// Get current index (for debugging)
    pub fn index(&self) -> usize {
        self.index
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_page_registration() {
        let mut fm = FocusManager::new();
        fm.register_page(vec![
            FocusTarget::CanvasField(0),
            FocusTarget::CanvasField(1),
            FocusTarget::Button("submit".into()),
        ]);

        assert_eq!(fm.current(), Some(FocusTarget::CanvasField(0)));
        assert!(fm.is_on_canvas());
    }

    #[test]
    fn test_navigation() {
        let mut fm = FocusManager::new();
        fm.register_page(vec![
            FocusTarget::CanvasField(0),
            FocusTarget::Button("ok".into()),
        ]);

        fm.next();
        assert_eq!(fm.current(), Some(FocusTarget::Button("ok".into())));

        fm.next(); // wraps
        assert_eq!(fm.current(), Some(FocusTarget::CanvasField(0)));

        fm.prev(); // wraps back
        assert_eq!(fm.current(), Some(FocusTarget::Button("ok".into())));
    }

    #[test]
    fn test_dialog_overlay() {
        let mut fm = FocusManager::new();
        fm.register_page(vec![FocusTarget::CanvasField(0)]);

        fm.show_dialog(vec!["OK".into(), "Cancel".into()]);
        assert_eq!(fm.current(), Some(FocusTarget::DialogButton(0)));

        fm.next();
        assert_eq!(fm.current(), Some(FocusTarget::DialogButton(1)));

        fm.hide_dialog();
        assert_eq!(fm.current(), Some(FocusTarget::CanvasField(0)));
    }

    #[test]
    fn test_is_focused() {
        let mut fm = FocusManager::new();
        fm.register_page(vec![
            FocusTarget::CanvasField(0),
            FocusTarget::Button("login".into()),
        ]);

        assert!(fm.is_focused(&FocusTarget::CanvasField(0)));
        assert!(!fm.is_focused(&FocusTarget::Button("login".into())));

        fm.next();
        assert!(!fm.is_focused(&FocusTarget::CanvasField(0)));
        assert!(fm.is_focused(&FocusTarget::Button("login".into())));
    }
}
