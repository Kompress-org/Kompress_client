// src/input_dsl/dispatcher.rs
use crate::input_dsl::key_chord::KeyChord;
use crate::input_dsl::registry::InputRegistry;
use crate::input_dsl::handler::InputHandler;

/// Central router that will later delegate actions to handlers.
///
/// Currently just a stub so everything compiles.
pub struct InputDispatcher {
    handlers: Vec<Box<dyn InputHandler>>,
}

impl InputDispatcher {
    pub fn new() -> Self {
        Self { handlers: Vec::new() }
    }

    pub fn register_handler(&mut self, handler: Box<dyn InputHandler>) {
        self.handlers.push(handler);
    }

    /// Stub: in future, will take a key event, look up in registry, dispatch
    pub fn try_dispatch(
        &mut self,
        _key_seq: &[KeyChord],
        _registry: &InputRegistry,
        _active_modes: &[&str],
    ) -> bool {
        false
    }
}
