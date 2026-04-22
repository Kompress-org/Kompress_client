// src/modes/handlers/event.rs
use crate::action_engine::action_decider::dispatcher::ActionDispatcher;
use crate::command_pipeline::resolver::CommandResolver;
use crate::input_pipeline::pipeline::InputPipeline;
use crate::modes::general::command_navigation::NavigationState;
use crate::pages::forms::AsyncComputedFieldUpdate;
use anyhow::Result;
use common::proto::komp_ac::search::search_response::Hit;
use tokio::sync::mpsc;
use tokio::sync::mpsc::unbounded_channel;

pub struct EventHandler {
    pub pipeline: InputPipeline,
    pub command_pipeline: CommandResolver,
    pub dispatcher: ActionDispatcher,
    pub navigation_state: NavigationState,
    pub search_result_sender: mpsc::UnboundedSender<Vec<Hit>>,
    pub search_result_receiver: mpsc::UnboundedReceiver<Vec<Hit>>,
    pub autocomplete_result_sender: mpsc::UnboundedSender<Vec<Hit>>,
    pub autocomplete_result_receiver: mpsc::UnboundedReceiver<Vec<Hit>>,
    pub computed_result_sender: mpsc::UnboundedSender<AsyncComputedFieldUpdate>,
    pub computed_result_receiver: mpsc::UnboundedReceiver<AsyncComputedFieldUpdate>,
}

impl EventHandler {
    pub fn new() -> Result<Self> {
        let (search_tx, search_rx) = unbounded_channel();
        let (autocomplete_tx, autocomplete_rx) = unbounded_channel();
        let (computed_tx, computed_rx) = unbounded_channel();
        Ok(EventHandler {
            navigation_state: NavigationState::new(),
            search_result_sender: search_tx,
            search_result_receiver: search_rx,
            pipeline: InputPipeline::new(400),
            command_pipeline: CommandResolver::default(),
            dispatcher: ActionDispatcher::new(),
            autocomplete_result_sender: autocomplete_tx,
            autocomplete_result_receiver: autocomplete_rx,
            computed_result_sender: computed_tx,
            computed_result_receiver: computed_rx,
        })
    }
}
