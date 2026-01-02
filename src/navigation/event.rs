// src/navigation/event.rs

use crate::buffer::AppView;

#[derive(Debug, Clone)]
pub enum AppEvent {
    Navigate(AppView),
    CloseBuffer,
    NextBuffer,
    PreviousBuffer,
}
