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

    /// Add N canvas fields (indices 0..n)
    pub fn canvas_fields(mut self, count: usize) -> Self {
        for i in 0..count {
            self.targets.push(FocusTarget::CanvasField(i));
        }
        self
    }

    /// Add a single canvas field at specific index
    pub fn canvas_field(mut self, index: usize) -> Self {
        self.targets.push(FocusTarget::CanvasField(index));
        self
    }

    /// Add a button by name
    pub fn button(mut self, name: impl Into<String>) -> Self {
        self.targets.push(FocusTarget::Button(name.into()));
        self
    }

    /// Add multiple buttons by name
    pub fn buttons(mut self, names: &[&str]) -> Self {
        for name in names {
            self.targets.push(FocusTarget::Button((*name).to_string()));
        }
        self
    }

    /// Add a custom target
    pub fn target(mut self, target: FocusTarget) -> Self {
        self.targets.push(target);
        self
    }

    /// Build the target list without registering
    pub fn build(self) -> Vec<FocusTarget> {
        self.targets
    }

    /// Register targets with the orchestrator
    pub fn register(self, orchestrator: &mut InputOrchestrator) {
        orchestrator.apply_focus_intent(FocusIntent::RegisterPage(self.targets));
    }
}

// CONVENIENCE FUNCTIONS
/// Quick builder for form-style pages (fields + action buttons)
pub fn form_page(field_count: usize, buttons: &[&str]) -> PageFocusBuilder {
    PageFocusBuilder::new()
        .canvas_fields(field_count)
        .buttons(buttons)
}

/// Quick builder for menu-style pages (only buttons)
pub fn menu_page(buttons: &[&str]) -> PageFocusBuilder {
    PageFocusBuilder::new().buttons(buttons)
}
