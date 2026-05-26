// src/modes/handlers/event.rs
use crate::action_engine::action_decider::dispatcher::ActionDispatcher;
use crate::command_pipeline::resolver::CommandResolver;
use crate::input_pipeline::pipeline::InputPipeline;
use crate::modes::general::command_navigation::NavigationState;
use crate::pages::forms::ReferenceSuggestionResult;
use anyhow::Result;
use tokio::sync::mpsc;
use tokio::sync::mpsc::unbounded_channel;

pub struct EventHandler {
    pub pipeline: InputPipeline,
    pub command_pipeline: CommandResolver,
    pub dispatcher: ActionDispatcher,
    pub navigation_state: NavigationState,
    pub autocomplete_result_sender: mpsc::UnboundedSender<ReferenceSuggestionResult>,
    pub autocomplete_result_receiver: mpsc::UnboundedReceiver<ReferenceSuggestionResult>,
}

impl EventHandler {
    pub fn new() -> Result<Self> {
        let (autocomplete_tx, autocomplete_rx) = unbounded_channel();
        Ok(EventHandler {
            navigation_state: NavigationState::new(),
            pipeline: InputPipeline::new(400),
            command_pipeline: CommandResolver::default(),
            dispatcher: ActionDispatcher::new(),
            autocomplete_result_sender: autocomplete_tx,
            autocomplete_result_receiver: autocomplete_rx,
        })
    }
}
