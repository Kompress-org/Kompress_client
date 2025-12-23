// src/action_decider/dispatcher.rs
use crate::action_engine::action_decider::handler::{ActionDecider, ActionResolution, PageIdentifier};
use crate::input_pipeline::response::PipelineResponse;

pub struct ActionDispatcher;

impl ActionDispatcher {
    pub fn new() -> Self {
        Self
    }

    pub fn resolve_intent(
        &self,
        response: PipelineResponse,
        mode_stack: &[String],
        current_focus: &PageIdentifier,
    ) -> ActionResolution {
        match response {
            PipelineResponse::Execute(action_id) => {
                ActionDecider::resolve(&action_id, mode_stack, current_focus)
            }
            PipelineResponse::Type(chord) => ActionResolution::Type(chord),
            PipelineResponse::Wait(hints) => ActionResolution::Wait(hints),
            PipelineResponse::Cancel => ActionResolution::Unresolved,
        }
    }
}
