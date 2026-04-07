// src/input_pipeline/sequence.rs
use crate::input_pipeline::key_chord::KeyChord;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ChordSequenceTracker {
    sequence: Vec<KeyChord>,
    last_ts: Option<Instant>,
    timeout: Duration,
}

impl ChordSequenceTracker {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            sequence: Vec::new(),
            last_ts: None,
            timeout: Duration::from_millis(timeout_ms),
        }
    }

    pub fn reset(&mut self) {
        self.sequence.clear();
        self.last_ts = None;
    }

    pub fn is_empty(&self) -> bool {
        self.sequence.is_empty()
    }

    pub fn maybe_expire(&mut self) {
        if let Some(last) = self.last_ts {
            if last.elapsed() > self.timeout {
                self.reset();
            }
        }
    }

    pub fn add(&mut self, chord: KeyChord) {
        self.maybe_expire();
        self.sequence.push(chord);
        self.last_ts = Some(Instant::now());
    }

    pub fn get(&self) -> &[KeyChord] {
        &self.sequence
    }
}
