// src/input_pipeline/pipeline.rs
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::registry::InputRegistry;
use crate::input_pipeline::sequence::ChordSequenceTracker;
use crate::input_pipeline::response::PipelineResponse;
use crossterm::event::KeyEvent;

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

        // 1. If we have an active sequence, try to continue it
        if !self.tracker.is_empty() {
            self.tracker.maybe_expire();
            if self.tracker.is_empty() {
                return PipelineResponse::Cancel;
            }

            self.tracker.add(chord);
            let current_seq = self.tracker.get();

            if let Some(action) = reg.match_action(current_seq, &modes_refs) {
                self.tracker.reset();
                return PipelineResponse::Execute(action);
            }

            let hints = reg.get_hints(current_seq, &modes_refs);
            if !hints.is_empty() {
                return PipelineResponse::Wait(hints);
            }

            // Sequence broken
            self.tracker.reset();
            return PipelineResponse::Cancel;
        }

        // 2. No active sequence. Is this chord a shortcut or a prefix?
        let single_seq = [chord];
        
        // Exact match for single key (e.g. 'q' for quit in ReadOnly)
        if let Some(action) = reg.match_action(&single_seq, &modes_refs) {
            return PipelineResponse::Execute(action);
        }

        // Is it a prefix? (e.g. 'space' or 'g')
        if reg.starts_sequence(&chord, &modes_refs) {
            self.tracker.add(chord);
            return PipelineResponse::Wait(reg.get_hints(&[chord], &modes_refs));
        }

        // 3. Not a shortcut, not a prefix -> Universal Transport (Type)
        PipelineResponse::Type(chord)
    }

    pub fn active(&self) -> bool {
        !self.tracker.is_empty()
    }
}
