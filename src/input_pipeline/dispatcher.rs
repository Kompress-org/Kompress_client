// src/input_pipeline/dispatcher.rs

use crate::input_pipeline::handler::{BindHandler, ActionContext};
use crate::input_pipeline::response::PipelineResponse;
use crate::modes::handlers::event::EventOutcome;
use anyhow::Result;

pub struct InputDispatcher;

impl InputDispatcher {
    pub fn new() -> Self { Self }

    pub async fn handle_response(
        &mut self,
        response: PipelineResponse,
        ctx: &mut ActionContext<'_>,
    ) -> Result<Option<EventOutcome>> {
        match response {
            PipelineResponse::Execute(action) => {
                // Route the named action to the consolidated BindHandler
                BindHandler::dispatch(&action, ctx).await
            }
            PipelineResponse::Type(_chord) => {
                // Return None to signal that the main loop should process this as a literal key
                Ok(None)
            }
            PipelineResponse::Wait(hints) => {
                // Here we would update a UI component to show the hints
                // For now, we return a special outcome to let the UI know hints are active
                tracing::info!("Sequence pending: {} options available", hints.len());
                Ok(Some(EventOutcome::Ok(String::new())))
            }
            PipelineResponse::Cancel => {
                tracing::info!("Input sequence canceled or timed out.");
                Ok(Some(EventOutcome::Ok(String::new())))
            }
        }
    }
}
