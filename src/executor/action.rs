// src/executor/action.rs
use crate::ui::handlers::context::DialogPurpose;

#[derive(Debug, Clone)]
pub enum AppAction {
    /// Request to perform a login over gRPC
    TriggerLogin {
        username: String,
        password: String,
    },
    /// Request to show a global dialog box
    ShowDialog {
        title: String,
        message: String,
        buttons: Vec<String>,
        purpose: DialogPurpose,
    },
    /// Request to hide the current dialog
    HideDialog,
    /// Request to close the application immediately
    ForceQuit,
}
