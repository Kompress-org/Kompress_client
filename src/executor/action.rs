// src/executor/action.rs
use crate::ui::handlers::context::DialogPurpose;
use crate::buffer::state::AppView;

#[derive(Debug, Clone)]
pub enum AppAction {
    // UI Effects
    ShowDialog {
        title: String,
        message: String,
        buttons: Vec<String>,
        purpose: DialogPurpose,
    },
    ShowLoading { title: String, message: String },
    HideDialog,
    
    // Notification
    SetCommandMessage(String),

    // Navigation
    Navigate(AppView),
    CloseBuffer,

    // Service/IO Effects
    TriggerLogin { username: String, password: String },
    SaveForm { path: String },
    // etc...
}
