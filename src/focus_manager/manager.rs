// src/focus_manager/manager.rs

use super::target::{FocusTarget, OverlayKind};
use crate::dialog::state::DialogData;
use crate::focus_manager::FocusQuery;
use crate::focus_manager::ModeHint;
use crate::picker::PickerData;
use crate::ui::handlers::context::DialogPurpose;

#[derive(Debug, Clone, PartialEq, Eq)]
enum OverlayPayload {
    Dialog(DialogData),
    Picker(PickerData),
}

/// The single source of truth for what has focus.
#[derive(Debug, Clone)]
pub struct FocusManager {
    inner: tui_pages::FocusManager<OverlayKind, OverlayPayload>,
    /// Ordered list of focusable targets for the current page
    targets: Vec<FocusTarget>,
    /// Current index into targets
    index: usize,
    /// Active overlay (takes priority over page targets)
    overlay: Option<OverlayFocus>,
    /// When inside a section, tracks which section and item index
    entered_section: Option<EnteredSection>,
}

/// Tracks state when focus is inside a section (e.g., navigating profiles within a pane)
#[derive(Debug, Clone)]
struct EnteredSection {
    section_id: usize,
    item_index: usize,
    item_count: usize,
}

/// Overlays that capture focus away from the page
#[derive(Debug, Clone)]
pub enum OverlayFocus {
    /// Simple overlay - just a kind
    Simple(OverlayKind),
    /// Dialog with full content and selection index
    Dialog {
        title: String,
        message: String,
        buttons: Vec<String>,
        purpose: Option<DialogPurpose>,
        is_loading: bool,
        index: usize,
    },
    Picker {
        data: PickerData,
    },
}

impl OverlayFocus {
    pub fn dialog(&self) -> Option<DialogData> {
        match self {
            OverlayFocus::Dialog {
                title,
                message,
                buttons,
                purpose,
                is_loading,
                ..
            } => Some(DialogData {
                title: title.clone(),
                message: message.clone(),
                buttons: buttons.clone(),
                purpose: *purpose,
                is_loading: *is_loading,
            }),
            _ => None,
        }
    }

    pub fn picker(&self) -> Option<PickerData> {
        match self {
            OverlayFocus::Picker { data } => Some(data.clone()),
            _ => None,
        }
    }
}

impl Default for FocusManager {
    fn default() -> Self {
        Self::new()
    }
}

impl FocusManager {
    pub fn new() -> Self {
        let mut this = Self {
            inner: tui_pages::FocusManager::new(),
            targets: Vec::new(),
            index: 0,
            overlay: None,
            entered_section: None,
        };
        this.inner.set_focus_wrap(tui_pages::FocusWrap::Clamp);
        this
    }

    fn rebuild_inner(&mut self) {
        self.inner
            .register_page(self.targets.iter().map(FocusTarget::to_tui).collect());
        self.inner.clear_overlay();

        if let Some(entered) = &self.entered_section {
            self.inner.enter_section_at(
                entered.section_id,
                entered.item_count,
                entered.item_index,
            );
        } else if let Some(target) = self.targets.get(self.index) {
            self.inner.set_focus(target.to_tui());
        }

        match &self.overlay {
            Some(OverlayFocus::Simple(kind)) => {
                self.inner
                    .open_overlay(tui_pages::FocusTarget::Overlay(kind.clone()));
            }
            Some(OverlayFocus::Dialog {
                title,
                message,
                buttons,
                purpose,
                is_loading,
                index,
            }) => {
                self.inner.show_modal(
                    OverlayPayload::Dialog(DialogData {
                        title: title.clone(),
                        message: message.clone(),
                        buttons: buttons.clone(),
                        purpose: *purpose,
                        is_loading: *is_loading,
                    }),
                    buttons.len(),
                );
                self.inner
                    .set_focus(tui_pages::FocusTarget::ModalItem(*index));
            }
            Some(OverlayFocus::Picker { data }) => {
                self.inner.show_modal(
                    OverlayPayload::Picker(data.clone()),
                    data.filtered_len(),
                );
            }
            None => {}
        }
    }

    // PAGE REGISTRATION
    /// Called by pages on load/activation to declare their focusable elements.
    pub fn register_page(&mut self, targets: Vec<FocusTarget>) {
        self.targets = targets;
        self.index = 0;
        self.entered_section = None; // Clear section state on page change
                                     // Don't clear overlay - dialog might still be open
        self.rebuild_inner();
    }

    /// Add a single target (useful for dynamic elements)
    pub fn add_target(&mut self, target: FocusTarget) {
        if !self.targets.contains(&target) {
            self.targets.push(target);
            self.rebuild_inner();
        }
    }

    /// Remove a target (useful when element is hidden)
    pub fn remove_target(&mut self, target: &FocusTarget) {
        if let Some(pos) = self.targets.iter().position(|t| t == target) {
            self.targets.remove(pos);
            if self.index >= self.targets.len() && !self.targets.is_empty() {
                self.index = self.targets.len() - 1;
            }
            self.rebuild_inner();
        }
    }

    // QUERY - What has focus?
    /// Get the currently focused target.
    /// Overlay focus takes priority over page focus.
    /// Section focus takes priority over top-level page targets.
    pub fn current(&self) -> Option<FocusTarget> {
        // Overlay takes priority over everything
        if let Some(overlay) = &self.overlay {
            return Some(match overlay {
                OverlayFocus::Simple(kind) => Self::kind_to_target(kind),
                OverlayFocus::Dialog { index, .. } => FocusTarget::DialogButton(*index),
                OverlayFocus::Picker { .. } => FocusTarget::Picker,
            });
        }

        // Section navigation takes priority over top-level targets
        if let Some(entered) = &self.entered_section {
            return Some(FocusTarget::SectionItem {
                section: entered.section_id,
                item: entered.item_index,
            });
        }

        // Page focus
        self.targets.get(self.index).cloned()
    }

    /// Convert OverlayKind back to FocusTarget
    fn kind_to_target(kind: &OverlayKind) -> FocusTarget {
        match kind {
            OverlayKind::CommandBar => FocusTarget::CommandBar,
            OverlayKind::SearchPalette => FocusTarget::SearchPalette,
            OverlayKind::FindFilePalette => FocusTarget::FindFilePalette,
            OverlayKind::Sidebar => FocusTarget::Sidebar,
            OverlayKind::Picker => FocusTarget::Picker,
        }
    }

    /// Check if a specific target is focused
    pub fn is_focused(&self, target: &FocusTarget) -> bool {
        self.current().as_ref() == Some(target)
    }

    /// Check if focus is on any canvas field
    pub fn is_on_canvas(&self) -> bool {
        self.targets
            .get(self.index)
            .map(|t| t.is_canvas())
            .unwrap_or(false)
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
    pub fn mode_hint(&self) -> ModeHint {
        use crate::focus_manager::KeyMode::Global;
        let backup = ModeHint::Stack(&[Global]);
        self.current().map(|t| t.mode_hint()).unwrap_or(backup)
    }

    // NAVIGATION - Move focus
    /// Move to next focusable target
    pub fn next(&mut self) {
        // Handle dialog navigation
        if let Some(OverlayFocus::Dialog { buttons, index, .. }) = &mut self.overlay {
            if !buttons.is_empty() && *index < buttons.len() - 1 {
                *index += 1; // No wrapping
            }
            self.rebuild_inner();
            return;
        }

        if let Some(OverlayFocus::Picker { data }) = &mut self.overlay {
            data.move_down();
            self.rebuild_inner();
            return;
        }

        // Other overlays don't have internal navigation
        if self.overlay.is_some() {
            return;
        }

        // Section navigation - move within section
        if let Some(entered) = &mut self.entered_section {
            if entered.item_index < entered.item_count - 1 {
                entered.item_index += 1;
            }
            self.rebuild_inner();
            return;
        }

        // If on canvas, don't navigate - canvas handles internal movement
        if self.is_on_canvas() {
            return;
        }

        // Normal navigation for buttons without wrap
        if !self.targets.is_empty() {
            for i in (self.index + 1)..self.targets.len() {
                if self.targets[i].is_top_level_navigable() {
                    self.index = i;
                    self.rebuild_inner();
                    break;
                }
            }
        }
    }

    /// Move to previous focusable target
    pub fn prev(&mut self) {
        // Handle dialog navigation
        if let Some(OverlayFocus::Dialog {
            buttons: _, index, ..
        }) = &mut self.overlay
        {
            if *index > 0 {
                *index -= 1; // No wrap
            }
            self.rebuild_inner();
            return;
        }

        if let Some(OverlayFocus::Picker { data }) = &mut self.overlay {
            data.move_up();
            self.rebuild_inner();
            return;
        }

        // Other overlays don't have internal navigation
        if self.overlay.is_some() {
            return;
        }

        // Section navigation - move within section
        if let Some(entered) = &mut self.entered_section {
            if entered.item_index > 0 {
                entered.item_index -= 1;
            }
            self.rebuild_inner();
            return;
        }

        // If on canvas, don't navigate
        if self.is_on_canvas() {
            return;
        }

        // Normal navigation for buttons - NO WRAP
        if !self.targets.is_empty() && self.index > 0 {
            for i in (0..self.index).rev() {
                if self.targets[i].is_top_level_navigable() {
                    self.index = i;
                    self.rebuild_inner();
                    break;
                }
            }
        }
    }

    /// Jump to a specific target
    pub fn set_focus(&mut self, target: FocusTarget) {
        // Check if it's an overlay target
        if let Some(kind) = target.to_overlay() {
            self.overlay = Some(OverlayFocus::Simple(kind));
            self.rebuild_inner();
            return;
        }

        // Handle dialog button focus
        if let FocusTarget::DialogButton(idx) = target {
            if let Some(OverlayFocus::Dialog { index, .. }) = &mut self.overlay {
                *index = idx;
            }
            self.rebuild_inner();
            return;
        }

        // Handle section focus - move to section in targets but don't enter it yet
        if let FocusTarget::Section(section_id) = target {
            if let Some(pos) = self
                .targets
                .iter()
                .position(|t| matches!(t, FocusTarget::Section(s) if *s == section_id))
            {
                if matches!(self.overlay, Some(OverlayFocus::Dialog { .. })) {
                    tracing::warn!("Blocked attempt to steal focus from Dialog to {:?}", target);
                    return;
                }
                self.index = pos;
                self.overlay = None;
                self.entered_section = None; // Clear section when leaving
                self.rebuild_inner();
            }
            return;
        }

        // Handle section item focus - update entered_section
        if let FocusTarget::SectionItem { section, item } = target {
            // Find the section in targets and enter it
            if let Some(pos) = self
                .targets
                .iter()
                .position(|t| matches!(t, FocusTarget::Section(s) if *s == section))
            {
                if matches!(self.overlay, Some(OverlayFocus::Dialog { .. })) {
                    tracing::warn!("Blocked attempt to steal focus from Dialog to {:?}", target);
                    return;
                }
                self.index = pos;
                self.overlay = None;
                // We don't know item_count here - use a placeholder, caller should call enter_section
                self.entered_section = Some(EnteredSection {
                    section_id: section,
                    item_index: item,
                    item_count: 1, // Placeholder - will be updated by enter_section
                });
                self.rebuild_inner();
            }
            return;
        }

        // Page target
        if let Some(pos) = self.targets.iter().position(|t| t == &target) {
            if matches!(self.overlay, Some(OverlayFocus::Dialog { .. })) {
                tracing::warn!("Blocked attempt to steal focus from Dialog to {:?}", target);
                return;
            }
            self.index = pos;
            self.overlay = None; // Clear overlay when focusing page element
            self.entered_section = None; // Clear section when navigating away
            self.rebuild_inner();
        }
    }

    /// Focus first canvas field (if any)
    pub fn focus_canvas(&mut self) {
        for (i, target) in self.targets.iter().enumerate() {
            if target.is_canvas() && target.is_top_level_navigable() {
                self.index = i;
                self.overlay = None;
                self.rebuild_inner();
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
                self.rebuild_inner();
                return;
            }
        }
    }

    // OVERLAY MANAGEMENT - Uniform API
    /// Open an overlay by FocusTarget
    /// No-op if target is not an overlay type
    pub fn open_overlay(&mut self, target: FocusTarget) {
        if let Some(kind) = target.to_overlay() {
            self.overlay = Some(OverlayFocus::Simple(kind));
            self.rebuild_inner();
        }
    }

    /// Close an overlay if it matches the target
    /// No-op if different overlay is open or target is not an overlay
    pub fn close_overlay(&mut self, target: FocusTarget) {
        let should_close = match (&self.overlay, target.to_overlay()) {
            (Some(OverlayFocus::Simple(current)), Some(requested)) => current == &requested,
            _ => false,
        };
        if should_close {
            self.overlay = None;
            self.rebuild_inner();
        }
    }

    /// Toggle an overlay
    pub fn toggle_overlay(&mut self, target: FocusTarget) {
        if self.is_overlay_open(&target) {
            self.close_overlay(target);
        } else {
            self.open_overlay(target);
        }
    }

    /// Check if a specific overlay is currently open
    pub fn is_overlay_open(&self, target: &FocusTarget) -> bool {
        match (&self.overlay, target.to_overlay()) {
            (Some(OverlayFocus::Simple(current)), Some(requested)) => current == &requested,
            _ => false,
        }
    }

    /// Show a dialog (special overlay with full content)
    pub fn show_dialog(&mut self, data: DialogData) {
        self.overlay = Some(OverlayFocus::Dialog {
            title: data.title,
            message: data.message,
            buttons: data.buttons,
            purpose: data.purpose,
            is_loading: data.is_loading,
            index: 0,
        });
        self.rebuild_inner();
    }

    pub fn show_picker(&mut self, data: PickerData) {
        self.overlay = Some(OverlayFocus::Picker { data });
        self.rebuild_inner();
    }

    /// Show a loading dialog
    pub fn show_loading(&mut self, title: &str, message: &str) {
        self.overlay = Some(OverlayFocus::Dialog {
            title: title.to_string(),
            message: message.to_string(),
            buttons: Vec::new(),
            purpose: None,
            is_loading: true,
            index: 0,
        });
        self.rebuild_inner();
    }

    /// Update dialog content (e.g., after async operation completes)
    pub fn update_dialog(
        &mut self,
        title: &str,
        message: &str,
        buttons: Vec<String>,
        purpose: DialogPurpose,
    ) {
        if let Some(OverlayFocus::Dialog { .. }) = &mut self.overlay {
            self.overlay = Some(OverlayFocus::Dialog {
                title: title.to_string(),
                message: message.to_string(),
                buttons,
                purpose: Some(purpose),
                is_loading: false,
                index: 0,
            });
            self.rebuild_inner();
        }
    }

    /// Check if dialog is visible
    pub fn is_dialog_visible(&self) -> bool {
        matches!(self.overlay, Some(OverlayFocus::Dialog { .. }))
    }

    /// Get dialog data for rendering
    pub fn get_dialog_data(&self) -> Option<DialogData> {
        match &self.overlay {
            Some(OverlayFocus::Dialog {
                title,
                message,
                buttons,
                purpose,
                is_loading,
                ..
            }) => Some(DialogData {
                title: title.clone(),
                message: message.clone(),
                buttons: buttons.clone(),
                purpose: *purpose,
                is_loading: *is_loading,
            }),
            _ => None,
        }
    }

    /// Get the selected button index
    pub fn get_dialog_index(&self) -> Option<usize> {
        match &self.overlay {
            Some(OverlayFocus::Dialog { index, .. }) => Some(*index),
            _ => None,
        }
    }

    pub fn get_picker_data(&self) -> Option<PickerData> {
        match &self.overlay {
            Some(OverlayFocus::Picker { data }) => Some(data.clone()),
            _ => None,
        }
    }

    pub fn get_picker_data_ref(&self) -> Option<&PickerData> {
        match &self.overlay {
            Some(OverlayFocus::Picker { data }) => Some(data),
            _ => None,
        }
    }

    pub fn get_picker_data_mut(&mut self) -> Option<&mut PickerData> {
        match &mut self.overlay {
            Some(OverlayFocus::Picker { data }) => Some(data),
            _ => None,
        }
    }

    pub fn picker_push_char(&mut self, ch: char) -> bool {
        if let Some(OverlayFocus::Picker { data }) = &mut self.overlay {
            data.push_char(ch);
            self.rebuild_inner();
            return true;
        }

        false
    }

    pub fn picker_pop_char(&mut self) -> bool {
        if let Some(OverlayFocus::Picker { data }) = &mut self.overlay {
            data.pop_char();
            self.rebuild_inner();
            return true;
        }

        false
    }

    /// Get dialog purpose for handling selection
    pub fn get_dialog_purpose(&self) -> Option<DialogPurpose> {
        match &self.overlay {
            Some(OverlayFocus::Dialog { purpose, .. }) => *purpose,
            _ => None,
        }
    }

    /// Hide dialog if one is open
    pub fn hide_dialog(&mut self) {
        if matches!(self.overlay, Some(OverlayFocus::Dialog { .. })) {
            self.overlay = None;
            self.rebuild_inner();
        }
    }

    /// Clear any overlay
    pub fn clear_overlay(&mut self) {
        self.overlay = None;
        self.rebuild_inner();
    }

    // CANVAS BOUNDARY HELPERS
    /// Called when canvas hits bottom boundary - move focus to first button
    pub fn exit_canvas_forward(&mut self) {
        for i in (self.index + 1)..self.targets.len() {
            if let Some(target) = self.targets.get(i) {
                if target.is_top_level_navigable() && !target.is_canvas() {
                    self.index = i;
                    self.rebuild_inner();
                    return;
                }
            }
        }
    }

    /// Called when canvas hits top boundary
    pub fn exit_canvas_backward(&mut self) {
        // TODO nonwrapping, there can be a bug. This is for exiting canvas and moving focus on the
        // buttons to prevent wrapping. Works on login, not tested on other pages, therefore marked
        for i in (0..self.index).rev() {
            if let Some(target) = self.targets.get(i) {
                if target.is_top_level_navigable() && !target.is_canvas() {
                    self.index = i;
                    self.rebuild_inner();
                    return;
                }
            }
        }
    }

    /// Called when button navigation needs to enter canvas
    pub fn enter_canvas(&mut self) {
        for (i, target) in self.targets.iter().enumerate() {
            if target.is_canvas() && target.is_top_level_navigable() {
                self.index = i;
                self.rebuild_inner();
                return;
            }
        }
    }

    // SECTION MANAGEMENT
    /// Enter the currently focused section, beginning navigation within it.
    /// Call this when user presses Enter on a Section target.
    pub fn enter_section(&mut self, item_count: usize) {
        // Don't enter section if there are no items
        if item_count == 0 {
            return;
        }
        // Only enter if we're currently on a Section target
        if let Some(FocusTarget::Section(section_id)) = self.targets.get(self.index) {
            self.entered_section = Some(EnteredSection {
                section_id: *section_id,
                item_index: 0,
                item_count,
            });
            self.rebuild_inner();
        }
    }

    pub fn enter_section_at(&mut self, section_id: usize, item_count: usize, item_index: usize) {
        if item_count == 0 {
            return;
        }

        if let Some(pos) = self
            .targets
            .iter()
            .position(|target| matches!(target, FocusTarget::Section(id) if *id == section_id))
        {
            self.index = pos;
            self.overlay = None;
            self.entered_section = Some(EnteredSection {
                section_id,
                item_index: item_index.min(item_count.saturating_sub(1)),
                item_count,
            });
            self.rebuild_inner();
        }
    }

    /// Leave the current section, returning to top-level section navigation.
    /// Call this when user presses Escape while inside a section.
    pub fn leave_section(&mut self) {
        self.entered_section = None;
        self.rebuild_inner();
    }

    /// Check if currently inside a section (navigating items within a pane)
    pub fn is_inside_section(&self) -> bool {
        self.entered_section.is_some()
    }

    /// Get the current section info if inside a section
    pub fn current_section(&self) -> Option<(usize, usize, usize)> {
        self.entered_section
            .as_ref()
            .map(|e| (e.section_id, e.item_index, e.item_count))
    }

    // DEBUG / INSPECTION
    /// Get all registered targets (for debugging)
    pub fn targets(&self) -> &[FocusTarget] {
        &self.targets
    }

    /// Get current index (for debugging)
    pub fn index(&self) -> usize {
        self.index
    }

    /// Create a read-only snapshot for rendering
    pub fn query(&self) -> FocusQuery {
        FocusQuery {
            current: self.current(),
        }
    }

    /// Get currently focused target with canvas field override
    pub fn current_with_canvas(&self, canvas_field: Option<usize>) -> Option<FocusTarget> {
        if let Some(overlay) = &self.overlay {
            return Some(match overlay {
                OverlayFocus::Simple(kind) => Self::kind_to_target(kind),
                OverlayFocus::Dialog { index, .. } => FocusTarget::DialogButton(*index),
                OverlayFocus::Picker { .. } => FocusTarget::Picker,
            });
        }

        let target = self.targets.get(self.index)?;

        if matches!(target, FocusTarget::CanvasField(_)) {
            if let Some(field) = canvas_field {
                return Some(FocusTarget::CanvasField(field));
            }
        }

        Some(target.clone())
    }
}
