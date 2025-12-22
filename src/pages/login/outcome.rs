// src/pages/login/outcome.rs

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginOutcome {
    ShowDialog {
        title: String,
        message: String,
        buttons: Vec<String>,
        purpose: crate::ui::handlers::context::DialogPurpose,
    },
    ShowLoading {
        title: String,
        message: String,
    },
    NavigateToIntro,
    StartLoginTask {
        username: String,
        password: String,
    },
    None,
}
