// src/tui/terminal/event_reader.rs

use anyhow::Result;
use crossterm::event::{self, Event};

pub struct EventReader;

impl EventReader {
    pub fn new() -> Self {
        Self
    }

    pub fn read_event(&self) -> Result<Event> {
        Ok(event::read()?)
    }
}

impl Default for EventReader {
    fn default() -> Self {
        Self::new()
    }
}
