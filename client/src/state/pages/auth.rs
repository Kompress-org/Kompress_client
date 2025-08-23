// src/state/pages/auth.rs

use canvas::{DataProvider, AppMode};

/// Represents the authenticated session state
#[derive(Default)]
pub struct AuthState {
    pub auth_token: Option<String>,
    pub user_id: Option<String>,
    pub role: Option<String>,
    pub decoded_username: Option<String>,
}

impl AuthState {
    pub fn new() -> Self {
        Self::default()
    }
}
