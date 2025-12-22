// src/pages/register/outcome.rs

use crate::ui::handlers::context::DialogPurpose;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterOutcome {
    ShowDialog {
        title: String,
        message: String,
        buttons: Vec<String>,
        purpose: DialogPurpose,
    },
    ShowLoading {
        title: String,
        message: String,
    },
    StartRegistrationTask {
        username: String,
        email: String,
        password: String,
        password_confirmation: String,
        role: String,
    },
    None,
}
