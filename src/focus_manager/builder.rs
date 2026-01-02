// src/focus_manager/builder.rs

use crate::focus_manager::{FocusTarget, FocusIntent};
use crate::action_engine::orchestrator::logic::InputOrchestrator;

/// Builder for declaratively constructing page focus targets.
///
/// # Example
/// ```rust
/// PageFocusBuilder::new()
///     .canvas_fields(2)
///     .button("login")
///     .button("return")
///     .register(orchestrator);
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

    pub fn build(self) -> Vec<FocusTarget> {
        self.targets
    }

    pub fn register(self, orchestrator: &mut InputOrchestrator) {
        orchestrator.apply_focus_intent(FocusIntent::RegisterPage(self.targets));
    }
}

pub fn form_page(field_count: usize, button_count: usize) -> PageFocusBuilder {
    let mut builder = PageFocusBuilder::new().canvas_fields(field_count);
    for i in 0..button_count {
        builder = builder.button(i);
    }
    builder
}

pub fn menu_page(button_count: usize) -> PageFocusBuilder {
    let mut builder = PageFocusBuilder::new();
    for i in 0..button_count {
        builder = builder.button(i);
    }
    builder
}
