// src/command_pipeline/resolver.rs

use crate::command_pipeline::registry::CommandRegistry;
use crate::command_pipeline::response::CommandResponse;
use crate::config::binds::config::Config;
use std::time::{Duration, Instant};
use tracing::debug;

/// The command-line equivalent of InputPipeline.
/// Resolves typed command strings to actions.
pub struct CommandResolver {
    registry: Option<CommandRegistry>,
    last_input_time: Option<Instant>,
    timeout: Duration,
}

impl CommandResolver {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            registry: None,
            last_input_time: None,
            timeout: Duration::from_millis(timeout_ms),
        }
    }

    pub fn ensure_registry(&mut self, config: &Config) {
        if self.registry.is_none() {
            self.registry = Some(CommandRegistry::load_from_config(config));
        }
    }

    /// Update the last input timestamp (call when user types)
    pub fn touch(&mut self) {
        self.last_input_time = Some(Instant::now());
    }

    /// Check if we've been idle past the timeout
    pub fn is_idle(&self) -> bool {
        self.last_input_time
            .map(|t| t.elapsed() > self.timeout)
            .unwrap_or(true)
    }

    /// Process command input and return resolution
    /// This is the main entry point (like InputPipeline::process)
    pub fn process(&mut self, input: &str, config: &Config) -> CommandResponse {
        self.ensure_registry(config);
        let reg = self.registry.as_ref().unwrap();

        let input = input.trim();

        if input.is_empty() {
            return CommandResponse::Empty;
        }

        debug!("CommandResolver: processing '{}'", input);

        // Check for exact match
        if let Some(action) = reg.match_action(input) {
            debug!("CommandResolver: exact match for '{}'", input);
            return CommandResponse::Execute(action);
        }

        // Check if it's a prefix of something
        if reg.is_prefix(input) {
            let hints = reg.get_hints(input);
            debug!("CommandResolver: prefix match, {} hints", hints.len());
            return CommandResponse::Incomplete(hints);
        }

        // No match at all
        debug!("CommandResolver: no match for '{}'", input);
        CommandResponse::Unknown
    }

    /// Get feedback message based on current state
    /// Call this periodically or on idle to update the UI message
    pub fn get_feedback(&mut self, input: &str, config: &Config) -> Option<String> {
        if input.trim().is_empty() {
            return None;
        }

        if !self.is_idle() {
            return None; // Still typing, no feedback yet
        }

        // User has paused - give feedback
        match self.process(input, config) {
            CommandResponse::Execute(_) => None, // Valid, no message needed
            CommandResponse::Incomplete(hints) => {
                let hint_str: Vec<String> = hints
                    .iter()
                    .take(5)
                    .map(|h| format!("{} ({})", h.alias, h.action_name))
                    .collect();
                Some(format!("[Incomplete: {}]", hint_str.join(", ")))
            }
            CommandResponse::Unknown => Some("[Unknown command]".to_string()),
            CommandResponse::Empty => None,
        }
    }

    /// Reset state (call when exiting command mode)
    pub fn reset(&mut self) {
        self.last_input_time = None;
    }
}

impl Default for CommandResolver {
    fn default() -> Self {
        Self::new(400) // 400ms default timeout
    }
}
