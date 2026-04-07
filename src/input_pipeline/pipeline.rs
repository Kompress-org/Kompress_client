// src/input_pipeline/pipeline.rs
use crate::action_engine::canvas_action::ResolvedAction;
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::registry::InputRegistry;
use crate::input_pipeline::response::PipelineResponse;
use crate::input_pipeline::sequence::ChordSequenceTracker;
use canvas::CanvasAction;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tracing::{debug, info};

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

        // Helper to detect typing modes (edit OR command)
        let is_edit = modes_refs.contains(&"edit");
        let is_command = modes_refs.contains(&"command");
        let is_typing_mode = is_edit || is_command;

        // Helper to detect if this is a plain character (no Ctrl/Alt)
        let is_plain_char = matches!(chord.code, KeyCode::Char(_))
            && (chord.modifiers == KeyModifiers::empty() || chord.modifiers == KeyModifiers::SHIFT);

        let effective_modes: Vec<&str> = if is_typing_mode && is_plain_char {
            modes_refs
                .iter()
                .filter(|m| **m != "general")
                .copied()
                .collect()
        } else {
            modes_refs.clone()
        };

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
            if let Some(action) = reg.match_action(&single_seq, &effective_modes) {
                PipelineResponse::Execute(action)
            } else if reg.starts_sequence(&chord, &effective_modes)
                && (!is_typing_mode || !is_plain_char)
            {
                self.tracker.add(chord);
                PipelineResponse::Wait(reg.get_hints(&[chord], &effective_modes))
            } else if is_typing_mode && is_plain_char {
                // CHANGED: Handle both edit and command mode
                if is_edit {
                    if let KeyCode::Char(c) = chord.code {
                        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::InsertChar(
                            c,
                        )))
                    } else {
                        PipelineResponse::Type(chord)
                    }
                } else {
                    // Command mode - pass through as Type for executor to handle
                    PipelineResponse::Type(chord)
                }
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
