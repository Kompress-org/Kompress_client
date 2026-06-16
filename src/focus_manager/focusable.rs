// src/focus_manager/focusable.rs

use super::target::FocusTarget;

/// Trait for components that have focusable elements.
/// Implement this on your page states.
///
/// # Example
/// ```rust
/// use client::focus_manager::{Focusable, FocusTarget};
///
/// // Example struct implementing Focusable
/// struct LoginFormState;
///
/// impl Focusable for LoginFormState {
///     fn focus_targets(&self) -> Vec<FocusTarget> {
///         vec![
///             FocusTarget::CanvasField(0),  // username
///             FocusTarget::CanvasField(1),  // password
///             FocusTarget::Button(0),        // login button
///             FocusTarget::Button(1),        // return button
///         ]
///     }
/// }
/// ```
pub trait Focusable {
    /// Returns the ordered list of focusable elements for this component.
    /// The order determines navigation sequence (next/prev).
    fn focus_targets(&self) -> Vec<FocusTarget>;

    /// Optional: called when focus changes to one of this component's targets
    fn on_focus_change(&mut self, _target: &FocusTarget) {}
}

/*
// Example implementations
// In src/pages/login/state.rs:

impl Focusable for LoginFormState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        vec![
            FocusTarget::CanvasField(0),  // username field
            FocusTarget::CanvasField(1),  // password field
            FocusTarget::Button("login".into()),
            FocusTarget::Button("return".into()),
        ]
    }
}

// In src/pages/intro/state.rs:

impl Focusable for IntroState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        vec![
            FocusTarget::Button("continue".into()),
            FocusTarget::Button("admin".into()),
            FocusTarget::Button("login".into()),
            FocusTarget::Button("register".into()),
        ]
    }
}

// In src/pages/forms/state.rs:

impl Focusable for FormState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut targets: Vec<FocusTarget> = (0..self.field_count())
            .map(FocusTarget::CanvasField)
            .collect();

        // Add page buttons if any
        targets.push(FocusTarget::Button("save".into()));
        targets.push(FocusTarget::Button("revert".into()));

        targets
    }
}
*/
