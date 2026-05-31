// src/action_engine/action_decider/dispatcher.rs
use crate::action_engine::action_decider::handler::{
    ActionDecider, ActionResolution, PageIdentifier,
};
use crate::action_engine::canvas_action::ResolvedAction;
use crate::focus_manager::FocusTarget;
use tui_pages::PipelineResponse;

pub struct ActionDispatcher;

impl ActionDispatcher {
    pub fn new() -> Self {
        Self
    }

    pub fn resolve_intent(
        &self,
        response: PipelineResponse<ResolvedAction>,
        focus_identity: &FocusTarget,
        current_page: &PageIdentifier,
    ) -> ActionResolution {
        match response {
            PipelineResponse::Execute(action) => {
                ActionDecider::resolve(&action, focus_identity, current_page)
            }
            PipelineResponse::Type(chord) => ActionResolution::Type(chord),
            PipelineResponse::Wait(hints) => ActionResolution::Wait(hints),
            PipelineResponse::Cancel => ActionResolution::Unresolved,
        }
    }
}

impl Default for ActionDispatcher {
    fn default() -> Self {
        Self::new()
    }
}
