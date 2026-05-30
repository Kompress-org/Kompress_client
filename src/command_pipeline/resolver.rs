// src/command_pipeline/resolver.rs

use crate::action_engine::canvas_action::ResolvedAction;
use crate::command_pipeline::registry;
use crate::command_pipeline::response::CommandResponse;
use crate::config::binds::config::Config;
use tracing::debug;

/// The command-line equivalent of InputPipeline.
/// Resolves typed command strings to actions.
pub struct CommandResolver {
    inner: tui_pages::CommandResolver<ResolvedAction>,
    timeout_ms: u64,
    loaded_config: bool,
}

impl CommandResolver {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            inner: tui_pages::CommandResolver::new(registry::system_defaults(), timeout_ms),
            timeout_ms,
            loaded_config: false,
        }
    }

    pub fn ensure_registry(&mut self, config: &Config) {
        if !self.loaded_config {
            self.inner =
                tui_pages::CommandResolver::new(registry::load_from_config(config), self.timeout_ms);
            self.loaded_config = true;
        }
    }

    /// Update the last input timestamp (call when user types)
    pub fn touch(&mut self) {
        self.inner.touch();
    }

    /// Check if we've been idle past the timeout
    pub fn is_idle(&self) -> bool {
        self.inner.is_idle()
    }

    /// Process command input and return resolution
    /// This is the main entry point (like InputPipeline::process)
    pub fn process(&mut self, input: &str, config: &Config) -> CommandResponse {
        self.ensure_registry(config);

        debug!("CommandResolver: processing '{}'", input);
        self.inner.process(input)
    }

    /// Get feedback message based on current state
    /// Call this periodically or on idle to update the UI message
    pub fn get_feedback(&mut self, input: &str, config: &Config) -> Option<String> {
        if input.trim().is_empty() || !self.is_idle() {
            return None;
        }

        self.ensure_registry(config);
        self.inner.get_feedback(input)
    }

    /// Reset state (call when exiting command mode)
    pub fn reset(&mut self) {
        self.inner.reset();
    }
}

impl Default for CommandResolver {
    fn default() -> Self {
        Self::new(400) // 400ms default timeout
    }
}
