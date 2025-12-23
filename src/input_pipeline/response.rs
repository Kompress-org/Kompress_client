// src/input_pipeline/response.rs

use crate::input_pipeline::key_chord::KeyChord;

#[derive(Debug, Clone)]
pub struct InputHint {
    pub key: KeyChord,
    pub action_id: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub enum PipelineResponse {
    /// A complete sequence matched an action in the catalog.
    Execute(String),
    /// No sequence started, and this key isn't a shortcut. Type it.
    Type(KeyChord),
    /// A sequence has started. Here are the possible next steps for the menu.
    Wait(Vec<InputHint>),
    /// The user pressed an invalid key or the sequence timed out.
    Cancel,
}
