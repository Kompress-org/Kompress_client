// src/focus_manager/builder.rs

use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};

/// Builder for declaratively constructing page focus targets.
///
/// # Example
/// ```rust
/// use client::focus_manager::{PageFocusBuilder, FocusTarget};
///
/// // Build targets with canvas fields and buttons
/// let targets = PageFocusBuilder::new()
///     .canvas_fields(2)  // username, password fields
///     .button(0)          // login button
///     .button(1)          // return button
///     .build();
/// ```
#[derive(Debug, Default, Clone)]
pub struct PageFocusBuilder {
    targets: Vec<FocusTarget>,
}

impl PageFocusBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn canvas_fields(mut self, count: usize) -> Self {
        for i in 0..count {
            self.targets.push(FocusTarget::CanvasField(i));
        }
        self
    }

    pub fn canvas_field(mut self, index: usize) -> Self {
        self.targets.push(FocusTarget::CanvasField(index));
        self
    }

    pub fn internal_canvas_field(mut self, index: usize) -> Self {
        self.targets.push(FocusTarget::InternalCanvasField(index));
        self
    }

    /// Add a button by index
    pub fn button(mut self, index: usize) -> Self {
        self.targets.push(FocusTarget::Button(index));
        self
    }

    /// Add multiple buttons by indices
    pub fn buttons(mut self, indices: &[usize]) -> Self {
        for &idx in indices {
            self.targets.push(FocusTarget::Button(idx));
        }
        self
    }

    pub fn target(mut self, target: FocusTarget) -> Self {
        self.targets.push(target);
        self
    }

    /// Add a section (a focusable pane/region that can be entered)
    pub fn section(mut self, id: usize) -> Self {
        self.targets.push(FocusTarget::Section(id));
        self
    }

    pub fn build(self) -> Vec<FocusTarget> {
        self.targets
    }

    pub fn register(self, orchestrator: &mut ClientFocusManager) {
        orchestrator.apply_client_focus_intent(FocusIntent::RegisterPage(FocusTarget::to_tui_vec(
            self.targets,
        )));
    }
}
