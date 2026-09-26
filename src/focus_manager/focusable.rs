// src/focus_manager/focusable.rs

use super::target::FocusTarget;

/// Trait for components that have focusable elements.
/// Implement this on your page states.
///
/// # Example
/// ```rust
/// use client::focus_manager::{Focusable, FocusTarget};
/// use client::pages::login::LoginButton;
///
/// // Example struct implementing Focusable
/// struct LoginFormState;
///
/// impl Focusable for LoginFormState {
///     fn focus_targets(&self) -> Vec<FocusTarget> {
///         vec![
///             FocusTarget::CanvasField(0),  // username
///             FocusTarget::CanvasField(1),  // password
///             FocusTarget::Button(LoginButton::Login.into()),        // login button
///             FocusTarget::Button(LoginButton::Return.into()),        // return button
///         ]
///     }
/// }
/// ```
pub trait Focusable {
    /// Returns the ordered list of focusable elements for this component.
    /// The order determines navigation sequence (next/prev).
    fn focus_targets(&self) -> Vec<FocusTarget>;

    fn section_item_count(&self, _app: &crate::state::app::state::AppState, _section: usize) -> usize {
        0
    }

    fn page_spec(&self, app: &crate::state::app::state::AppState) -> tui_pages::PageSpec<crate::modes::handlers::event::ClientTuiApplication> {
        crate::pages::widgets::page_spec(self.focus_targets(), |section| self.section_item_count(app, section))
    }

    /// Optional: called when focus changes to one of this component's targets
    fn on_focus_change(&mut self, _target: &FocusTarget) {}
}
