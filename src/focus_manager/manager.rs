// src/focus_manager/manager.rs

use super::target::{FocusTarget, OverlayKind};
use crate::dialog::state::DialogData;
use crate::focus_manager::FocusQuery;
use crate::focus_manager::ModeHint;
use crate::picker::PickerData;
use crate::ui::handlers::context::DialogPurpose;
use tui_pages::FocusController;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayPayload {
    Dialog(DialogData),
    Picker(PickerData),
}

pub type OverlayFocus = tui_pages::OverlayFocus<OverlayKind, OverlayPayload>;

/// The single source of truth for what has focus.
#[derive(Debug, Clone)]
pub struct FocusManager {
    inner: tui_pages::FocusManager<OverlayKind, OverlayPayload>,
    /// Ordered list of focusable targets for the current page
    targets: Vec<FocusTarget>,
    /// Item counts are app metadata for legacy query helpers; focus movement is owned by tui-pages.
    section_items: Vec<(usize, usize)>,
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
            section_items: Vec::new(),
        };
        this.inner.set_focus_wrap(tui_pages::FocusWrap::Clamp);
        this
    }

    fn register_tui_page(&mut self) {
        self.inner
            .register_page(self.targets.iter().map(FocusTarget::to_tui).collect());
    }

    fn upsert_section_count(&mut self, section_id: usize, item_count: usize) {
        if let Some((_, count)) = self
            .section_items
            .iter_mut()
            .find(|(id, _)| *id == section_id)
        {
            *count = item_count;
        } else {
            self.section_items.push((section_id, item_count));
        }
    }

    fn sync_picker_selection_from_modal_index(&mut self) {
        let Some(tui_pages::FocusTarget::ModalItem(index)) = self.inner.current() else {
            return;
        };

        if let Some(tui_pages::OverlayFocus::Modal {
            data: OverlayPayload::Picker(data),
            ..
        }) = self.inner.overlay_mut()
        {
            data.selected_filtered_index = Some(index);
        }
    }

    fn map_current_target(&self) -> Option<FocusTarget> {
        match self.inner.overlay() {
            Some(tui_pages::OverlayFocus::Simple(kind)) => Some(Self::kind_to_target(kind)),
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(_),
                index,
                ..
            }) => Some(FocusTarget::DialogButton(*index)),
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Picker(_),
                ..
            }) => Some(FocusTarget::Picker),
            None => self.inner.current().map(FocusTarget::from_tui),
        }
    }

    // PAGE REGISTRATION
    /// Called by pages on load/activation to declare their focusable elements.
    pub fn register_page(&mut self, targets: Vec<FocusTarget>) {
        self.targets = targets;
        self.section_items.clear();
        self.register_tui_page();
    }

    /// Add a single target (useful for dynamic elements)
    pub fn add_target(&mut self, target: FocusTarget) {
        if !self.targets.contains(&target) {
            self.inner.add_target(target.to_tui());
            self.targets.push(target);
        }
    }

    /// Remove a target (useful when element is hidden)
    pub fn remove_target(&mut self, target: &FocusTarget) {
        if let Some(pos) = self.targets.iter().position(|t| t == target) {
            self.targets.remove(pos);
            self.inner.remove_target(&target.to_tui());
        }
    }

    // QUERY - What has focus?
    /// Get the currently focused target.
    /// Overlay focus takes priority over page focus.
    /// Section focus takes priority over top-level page targets.
    pub fn current(&self) -> Option<FocusTarget> {
        self.map_current_target()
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
        self.current().map(|t| t.is_canvas()).unwrap_or(false)
    }

    /// Check if focus is on any button
    pub fn is_on_button(&self) -> bool {
        self.current().map(|t| t.is_button()).unwrap_or(false)
    }

    /// Check if an overlay is active
    pub fn has_overlay(&self) -> bool {
        self.inner.has_overlay()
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
        self.inner.next();
        self.sync_picker_selection_from_modal_index();
    }

    /// Move to previous focusable target
    pub fn prev(&mut self) {
        self.inner.prev();
        self.sync_picker_selection_from_modal_index();
    }

    /// Jump to a specific target
    pub fn set_focus(&mut self, target: FocusTarget) {
        if let FocusTarget::SectionItem { section, item } = target {
            let item_count = self
                .section_items
                .iter()
                .find(|(id, _)| *id == section)
                .map(|(_, count)| *count)
                .unwrap_or(item.saturating_add(1));
            self.inner.enter_section_at(section, item_count, item);
            return;
        }

        self.inner.set_focus(target.to_tui());
    }

    /// Focus first canvas field (if any)
    pub fn focus_canvas(&mut self) {
        for target in &self.targets {
            if target.is_canvas() && target.is_top_level_navigable() {
                self.inner.set_focus(target.to_tui());
                return;
            }
        }
    }

    /// Focus first button (if any)
    pub fn focus_buttons(&mut self) {
        for target in &self.targets {
            if target.is_button() {
                self.inner.set_focus(target.to_tui());
                return;
            }
        }
    }

    // OVERLAY MANAGEMENT - Uniform API
    /// Open an overlay by FocusTarget
    /// No-op if target is not an overlay type
    pub fn open_overlay(&mut self, target: FocusTarget) {
        self.inner.open_overlay(target.to_tui());
    }

    /// Close an overlay if it matches the target
    /// No-op if different overlay is open or target is not an overlay
    pub fn close_overlay(&mut self, target: FocusTarget) {
        self.inner.close_overlay(target.to_tui());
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
        self.inner.is_overlay_open(&target.to_tui())
    }

    /// Show a dialog (special overlay with full content)
    pub fn show_dialog(&mut self, data: DialogData) {
        let count = data.buttons.len();
        self.inner.show_modal(OverlayPayload::Dialog(data), count);
    }

    pub fn show_picker(&mut self, data: PickerData) {
        let count = data.filtered_len();
        self.inner.show_modal(OverlayPayload::Picker(data), count);
    }

    /// Show a loading dialog
    pub fn show_loading(&mut self, title: &str, message: &str) {
        self.inner.show_modal(
            OverlayPayload::Dialog(DialogData::loading(title, message)),
            0,
        );
    }

    /// Update dialog content (e.g., after async operation completes)
    pub fn update_dialog(
        &mut self,
        title: &str,
        message: &str,
        buttons: Vec<String>,
        purpose: DialogPurpose,
    ) {
        if matches!(
            self.inner.overlay(),
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(_),
                ..
            })
        ) {
            self.inner.apply_focus_intent(tui_pages::FocusIntent::UpdateModal {
                count: buttons.len(),
                data: OverlayPayload::Dialog(DialogData {
                    title: title.to_string(),
                    message: message.to_string(),
                    buttons,
                    purpose: Some(purpose),
                    is_loading: false,
                }),
            });
        }
    }

    /// Check if dialog is visible
    pub fn is_dialog_visible(&self) -> bool {
        matches!(
            self.inner.overlay(),
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(_),
                ..
            })
        )
    }

    /// Get dialog data for rendering
    pub fn get_dialog_data(&self) -> Option<DialogData> {
        match self.inner.overlay() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(data),
                ..
            }) => Some(data.clone()),
            _ => None,
        }
    }

    /// Get the selected button index
    pub fn get_dialog_index(&self) -> Option<usize> {
        match self.inner.overlay() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(_),
                index,
                ..
            }) => Some(*index),
            _ => None,
        }
    }

    pub fn get_picker_data(&self) -> Option<PickerData> {
        match self.inner.overlay() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Picker(data),
                ..
            }) => Some(data.clone()),
            _ => None,
        }
    }

    pub fn get_picker_data_ref(&self) -> Option<&PickerData> {
        match self.inner.overlay() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Picker(data),
                ..
            }) => Some(data),
            _ => None,
        }
    }

    pub fn get_picker_data_mut(&mut self) -> Option<&mut PickerData> {
        // TODO: Replace direct mutable picker access with tui-pages modal update hooks.
        match self.inner.overlay_mut() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Picker(data),
                ..
            }) => Some(data),
            _ => None,
        }
    }

    pub fn picker_push_char(&mut self, ch: char) -> bool {
        if let Some(tui_pages::OverlayFocus::Modal {
            data: OverlayPayload::Picker(data),
            index,
            count,
        }) = self.inner.overlay_mut()
        {
            data.push_char(ch);
            *count = data.filtered_len();
            *index = data.selected_filtered_index.unwrap_or(0).min(count.saturating_sub(1));
            return true;
        }

        false
    }

    pub fn picker_pop_char(&mut self) -> bool {
        if let Some(tui_pages::OverlayFocus::Modal {
            data: OverlayPayload::Picker(data),
            index,
            count,
        }) = self.inner.overlay_mut()
        {
            data.pop_char();
            *count = data.filtered_len();
            *index = data.selected_filtered_index.unwrap_or(0).min(count.saturating_sub(1));
            return true;
        }

        false
    }

    /// Get dialog purpose for handling selection
    pub fn get_dialog_purpose(&self) -> Option<DialogPurpose> {
        match self.inner.overlay() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(data),
                ..
            }) => data.purpose,
            _ => None,
        }
    }

    /// Hide dialog if one is open
    pub fn hide_dialog(&mut self) {
        if self.is_dialog_visible() {
            self.inner.clear_overlay();
        }
    }

    /// Clear any overlay
    pub fn clear_overlay(&mut self) {
        self.inner.clear_overlay();
    }

    // CANVAS BOUNDARY HELPERS
    /// Called when canvas hits bottom boundary - move focus to first button
    pub fn exit_canvas_forward(&mut self) {
        self.inner.exit_canvas_forward();
    }

    /// Called when canvas hits top boundary
    pub fn exit_canvas_backward(&mut self) {
        self.inner.exit_canvas_backward();
    }

    /// Called when button navigation needs to enter canvas
    pub fn enter_canvas(&mut self) {
        for target in &self.targets {
            if target.is_canvas() && target.is_top_level_navigable() {
                self.inner.set_focus(target.to_tui());
                return;
            }
        }
    }

    // SECTION MANAGEMENT
    /// Enter the currently focused section, beginning navigation within it.
    /// Call this when user presses Enter on a Section target.
    pub fn enter_section(&mut self, item_count: usize) {
        if item_count == 0 {
            return;
        }

        if let Some(FocusTarget::Section(section_id)) = self.current() {
            self.upsert_section_count(section_id, item_count);
        }
        self.inner.enter_section(item_count);
    }

    pub fn enter_section_at(&mut self, section_id: usize, item_count: usize, item_index: usize) {
        if item_count == 0 {
            return;
        }

        self.upsert_section_count(section_id, item_count);
        self.inner
            .enter_section_at(section_id, item_count, item_index);
    }

    /// Leave the current section, returning to top-level section navigation.
    /// Call this when user presses Escape while inside a section.
    pub fn leave_section(&mut self) {
        self.inner.leave_section();
    }

    pub fn apply_focus_intent(&mut self, intent: crate::focus_manager::FocusIntent) {
        match &intent {
            crate::focus_manager::FocusIntent::RegisterPage(targets) => {
                self.targets = targets.clone();
                self.section_items.clear();
            }
            crate::focus_manager::FocusIntent::RegisterPageAndEnterSection {
                targets,
                section,
                item_count,
                ..
            } => {
                self.targets = targets.clone();
                self.section_items.clear();
                self.upsert_section_count(*section, *item_count);
            }
            crate::focus_manager::FocusIntent::EnterSection { item_count } => {
                if let Some(FocusTarget::Section(section_id)) = self.current() {
                    self.upsert_section_count(section_id, *item_count);
                }
            }
            crate::focus_manager::FocusIntent::Set(FocusTarget::SectionItem { section, item }) => {
                self.set_focus(FocusTarget::SectionItem {
                    section: *section,
                    item: *item,
                });
                return;
            }
            _ => {}
        }

        if let Some(intent) = intent.to_tui() {
            self.inner.apply_focus_intent(intent);
            self.sync_picker_selection_from_modal_index();
        }
    }

    /// Check if currently inside a section (navigating items within a pane)
    pub fn is_inside_section(&self) -> bool {
        matches!(
            self.inner.current(),
            Some(tui_pages::FocusTarget::SectionItem { .. })
        )
    }

    /// Get the current section info if inside a section
    pub fn current_section(&self) -> Option<(usize, usize, usize)> {
        let Some(tui_pages::FocusTarget::SectionItem { section, item }) = self.inner.current()
        else {
            return None;
        };
        let item_count = self
            .section_items
            .iter()
            .find(|(id, _)| *id == section)
            .map(|(_, count)| *count)
            .unwrap_or(item.saturating_add(1));
        Some((section, item, item_count))
    }

    // DEBUG / INSPECTION
    /// Get all registered targets (for debugging)
    pub fn targets(&self) -> &[FocusTarget] {
        &self.targets
    }

    /// Get current index (for debugging)
    pub fn index(&self) -> usize {
        match self.inner.current().map(FocusTarget::from_tui) {
            Some(FocusTarget::SectionItem { section, .. }) => self
                .targets
                .iter()
                .position(|target| matches!(target, FocusTarget::Section(id) if *id == section))
                .unwrap_or(0),
            Some(current) => self
                .targets
                .iter()
                .position(|target| target == &current)
                .unwrap_or(0),
            None => 0,
        }
    }

    /// Create a read-only snapshot for rendering
    pub fn query(&self) -> FocusQuery {
        FocusQuery {
            current: self.current(),
        }
    }

    /// Get currently focused target with canvas field override
    pub fn current_with_canvas(&self, canvas_field: Option<usize>) -> Option<FocusTarget> {
        let target = self.current()?;

        if matches!(target, FocusTarget::CanvasField(_)) {
            if let Some(field) = canvas_field {
                return Some(FocusTarget::CanvasField(field));
            }
        }

        Some(target.clone())
    }
}
