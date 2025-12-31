// src/events/mod.rs

use crate::buffer::AppView;

#[derive(Debug, Clone)]
pub enum AppEvent {
    Navigate(AppView),
    CloseBuffer,
    NextBuffer,
    PreviousBuffer,
}
