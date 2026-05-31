// src/modes/handlers/event.rs
use crate::action_engine::action_decider::dispatcher::ActionDispatcher;
use crate::action_engine::canvas_action::ResolvedAction;
use crate::command_registry;
use crate::config::binds::Config;
use crate::input_registry;
use crate::modes::general::command_navigation::NavigationState;
use crate::pages::forms::ReferenceSuggestionResult;
use anyhow::Result;
use tokio::sync::mpsc;
use tokio::sync::mpsc::unbounded_channel;
use tui_pages::{CommandResolver, InputPipeline};

pub struct EventHandler {
    pub pipeline: InputPipeline<ResolvedAction>,
    pub command_resolver: CommandResolver<ResolvedAction>,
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
            pipeline: input_registry::build_pipeline(config, 400),
            command_resolver: command_registry::build_resolver(config, 400),
            dispatcher: ActionDispatcher::new(),
            autocomplete_result_sender: autocomplete_tx,
            autocomplete_result_receiver: autocomplete_rx,
        })
    }
}
