// src/input_pipeline/pipeline.rs
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::registry::InputRegistry;
use crate::input_pipeline::sequence::ChordSequenceTracker;
use crate::input_pipeline::response::PipelineResponse;
use crossterm::event::KeyEvent;
use tracing::{info, debug};

pub struct InputPipeline {
    pub registry: Option<InputRegistry>,
    pub tracker: ChordSequenceTracker,
}

impl InputPipeline {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            registry: None,
            tracker: ChordSequenceTracker::new(timeout_ms),
        }
    }

    pub fn ensure_registry(&mut self, config: &crate::config::binds::config::Config) {
        if self.registry.is_none() {
            self.registry = Some(InputRegistry::load_from_config(config));
        }
    }

    pub fn process(
        &mut self,
        event: KeyEvent,
        modes: Vec<String>,
        config: &crate::config::binds::config::Config,
    ) -> PipelineResponse {
        self.ensure_registry(config);
        let reg = self.registry.as_ref().unwrap();
        let chord = KeyChord::from_event(&event);
        let modes_refs: Vec<&str> = modes.iter().map(|s| s.as_str()).collect();

        let response = if !self.tracker.is_empty() {
            self.tracker.maybe_expire();
            if self.tracker.is_empty() {
                PipelineResponse::Cancel
            } else {
                self.tracker.add(chord);
                let current_seq = self.tracker.get();

                if let Some(action) = reg.match_action(current_seq, &modes_refs) {
                    self.tracker.reset();
                    PipelineResponse::Execute(action)
                } else {
                    let hints = reg.get_hints(current_seq, &modes_refs);
                    if !hints.is_empty() {
                        PipelineResponse::Wait(hints)
                    } else {
                        self.tracker.reset();
                        PipelineResponse::Cancel
                    }
                }
            }
        } else {
            let single_seq = [chord];
            if let Some(action) = reg.match_action(&single_seq, &modes_refs) {
                PipelineResponse::Execute(action)
            } else if reg.starts_sequence(&chord, &modes_refs) {
                self.tracker.add(chord);
                PipelineResponse::Wait(reg.get_hints(&[chord], &modes_refs))
            } else {
                PipelineResponse::Type(chord)
            }
        };

        debug!(
            "Input: {:?} → {:?} (modes: {:?})",
            event.code,
            match &response {
                PipelineResponse::Execute(a) => format!("Execute({:?})", a),
                PipelineResponse::Wait(_) => "WaitSequence".to_string(),
                PipelineResponse::Cancel => "Cancel".to_string(),
                PipelineResponse::Type(_) => "TypeInput".to_string(),
            },
            modes
        );

        response
    }

    pub fn active(&self) -> bool {
        !self.tracker.is_empty()
    }
}
