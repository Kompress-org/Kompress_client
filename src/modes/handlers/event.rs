// src/modes/handlers/event.rs
use crate::action_engine::action_decider::dispatcher::ActionDispatcher;
use crate::command_pipeline::{self, CommandResolver};
use crate::config::binds::Config;
use crate::input_pipeline::{self, InputPipeline};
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
    pub fn new(config: &Config) -> Result<Self> {
        let (autocomplete_tx, autocomplete_rx) = unbounded_channel();
        Ok(EventHandler {
            navigation_state: NavigationState::new(),
            pipeline: input_pipeline::build_pipeline(config, 400),
            command_pipeline: command_pipeline::build_resolver(config, 400),
            dispatcher: ActionDispatcher::new(),
            autocomplete_result_sender: autocomplete_tx,
            autocomplete_result_receiver: autocomplete_rx,
        })
    }
}
