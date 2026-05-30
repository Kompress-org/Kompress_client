// src/input_pipeline/pipeline.rs
use crate::action_engine::canvas_action::ResolvedAction;
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::registry;
use crate::input_pipeline::response::PipelineResponse;
use canvas::CanvasAction;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tracing::debug;

pub struct InputPipeline {
    inner: Option<tui_pages::InputPipeline<ResolvedAction>>,
    timeout_ms: u64,
}

impl InputPipeline {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            inner: None,
            timeout_ms,
        }
    }

    pub fn ensure_registry(&mut self, config: &crate::config::binds::config::Config) {
        if self.inner.is_none() {
            self.inner = Some(tui_pages::InputPipeline::new(
                registry::load_from_config(config),
                self.timeout_ms,
            ));
        }
    }

    pub fn process(
        &mut self,
        event: KeyEvent,
        modes: Vec<String>,
        accepts_text_input: bool,
        config: &crate::config::binds::config::Config,
    ) -> PipelineResponse {
        self.ensure_registry(config);
        let chord = KeyChord {
            code: event.code,
            modifiers: event.modifiers,
        };
        let modes_refs: Vec<&str> = modes.iter().map(String::as_str).collect();

        let is_insert = modes_refs.contains(&"ins");
        let is_plain_char = matches!(chord.code, KeyCode::Char(_))
            && (chord.modifiers == KeyModifiers::empty() || chord.modifiers == KeyModifiers::SHIFT);

        let mut response = self
            .inner
            .as_mut()
            .expect("input registry is initialized")
            .process(event, &modes, accepts_text_input);

        if accepts_text_input && is_insert && is_plain_char {
            if let PipelineResponse::Type(chord) = response {
                if let KeyCode::Char(c) = chord.code {
                    response =
                        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::InsertChar(
                            c,
                        )));
                } else {
                    response = PipelineResponse::Type(chord);
                }
            };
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
        self.inner.as_ref().map(|inner| inner.active()).unwrap_or(false)
    }
}
