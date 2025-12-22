// src/input_dsl/handler.rs
/// Trait implemented by anything that wants to receive input actions.
///
/// This is just the definition; nothing uses it yet.
pub trait InputHandler {
    /// Return mode or scope identifiers this handler cares about.
    fn active_modes(&self) -> Vec<&'static str> { Vec::new() }

    /// Handle an action string; return true if consumed.
    fn handle_action(&mut self, _action: &str) -> bool { false }
}
