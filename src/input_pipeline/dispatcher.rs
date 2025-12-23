// src/input_pipeline/dispatcher.rs

use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::registry::InputRegistry;
use crate::input_pipeline::handler::BindHandler;
use crate::state::app::state::AppState;
use crate::pages::Router;

/// Main bridge between InputRegistry (key → action) and BindHandler (who executes).
pub struct InputDispatcher;

impl InputDispatcher {
    pub fn new() -> Self { Self }

    pub fn dispatch(
        &mut self,
        key_seq: &[KeyChord],
        registry: &InputRegistry,
        modes: &[&str],
        app_state: &mut AppState,
        router: &mut Router,
    ) -> bool {
        if let Some(action) = registry.match_action(key_seq, modes) {
            tracing::info!("InputDispatcher resolved key sequence => '{}'", action);
            return BindHandler::dispatch(&action, app_state, router);
        }
        false
    }
}
