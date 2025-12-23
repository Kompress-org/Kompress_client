// src/input_pipeline/dsl_input.rs
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::registry::InputRegistry;
use crate::input_pipeline::sequence::ChordSequenceTracker;
use crate::modes::handlers::mode_manager::AppMode;
use crossterm::event::KeyEvent;
use tracing::info;

#[derive(Debug)]
pub enum DslResolution {
    Matched(String),
    Pending,
    None,
}

#[derive(Debug)]
pub struct DslInput {
    pub registry: Option<InputRegistry>,
    pub tracker: ChordSequenceTracker,
    pub timeout_ms: u64,
}

impl DslInput {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            registry: None,
            tracker: ChordSequenceTracker::new(timeout_ms),
            timeout_ms,
        }
    }

    pub fn reset(&mut self) {
        self.tracker.reset();
    }

    pub fn active(&self) -> bool {
        !self.tracker.is_empty()
    }

    pub fn ensure_registry(&mut self, config: &crate::config::binds::config::Config) {
        if self.registry.is_none() {
            self.registry = Some(config.build_input_registry());
            if let Some(reg) = &self.registry {
                info!("DSL registry built ({} bindings)", reg.total_bindings());
            }
        }
    }

    pub fn resolve(
        &mut self,
        key_event: KeyEvent,
        mode: AppMode,
        config: &crate::config::binds::config::Config,
    ) -> DslResolution {
        self.ensure_registry(config);
        let Some(reg) = &self.registry else { return DslResolution::None; };

        let chord = KeyChord::from_event(&key_event);
        self.tracker.maybe_expire();
        self.tracker.add(chord);

        let modes: Vec<&str> = match mode {
            AppMode::Command => vec!["command", "common", "global"],
            AppMode::General => vec!["general", "common", "global"],
        };

        // exact match first
        if let Some(action) = reg.match_action(self.tracker.get(), &modes) {
            self.tracker.reset();
            return DslResolution::Matched(action);
        }

        // partial sequence
        if reg.is_prefix(self.tracker.get(), &modes) {
            return DslResolution::Pending;
        }

        // fallback: single key chord
        self.tracker.reset();
        if let Some(action) = reg.match_action(&[chord], &modes) {
            return DslResolution::Matched(action);
        }

        DslResolution::None
    }
}
