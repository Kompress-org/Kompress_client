// src/action_engine/action_decider/dispatcher.rs
use crate::action_engine::action_decider::handler::{ActionDecider, ActionResolution, PageIdentifier};
use crate::action_engine::orchestrator::focus::FocusIdentity;
use crate::input_pipeline::response::PipelineResponse;

pub struct ActionDispatcher;

impl ActionDispatcher {
    pub fn new() -> Self { Self }

    pub fn resolve_intent(
        &self,
        response: PipelineResponse,
        focus_identity: &FocusIdentity, // CHANGED from mode_stack
        current_page: &PageIdentifier,
    ) -> ActionResolution {
        match response {
            PipelineResponse::Execute(action_id) => {
                ActionDecider::resolve(&action_id, focus_identity, current_page)
            }
            PipelineResponse::Type(chord) => ActionResolution::Type(chord),
            PipelineResponse::Wait(hints) => ActionResolution::Wait(hints),
            PipelineResponse::Cancel => ActionResolution::Unresolved,
        }
    }
}
