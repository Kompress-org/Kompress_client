// src/input_pipeline/response.rs

use crate::action_engine::canvas_action::ResolvedAction;
use crate::input_pipeline::key_chord::KeyChord;

#[derive(Debug, Clone)]
pub struct InputHint {
    pub key: KeyChord,
    pub action: ResolvedAction,
}

#[derive(Debug, Clone)]
pub enum PipelineResponse {
    /// A complete sequence matched an action (e.g., 'space b r' -> "revert").
    Execute(ResolvedAction),
    /// No shortcut or sequence found. Treat as a literal character (e.g., 'a' in command mode).
    Type(KeyChord),
    /// A sequence has started. Show these hints in the "Which-Key" menu.
    Wait(Vec<InputHint>),
    /// The sequence was invalid or timed out. Reset the hint UI.
    Cancel,
}
