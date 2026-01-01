// src/events/mod.rs

use crate::buffer::AppView;

// TODO move this where it belongs later on
#[derive(Debug, Clone)]
pub enum AppEvent {
    Navigate(AppView),
    CloseBuffer,
    NextBuffer,
    PreviousBuffer,
}
