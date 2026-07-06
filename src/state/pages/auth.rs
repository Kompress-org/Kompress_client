// src/state/pages/auth.rs

use crate::buffer::AppView;

/// Strongly typed user roles
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserRole {
    Admin,
    Moderator,
    Accountant,
    Viewer,
    Unknown(String), // fallback for unexpected roles
}

impl UserRole {
    pub fn map_from_string(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "admin" => UserRole::Admin,
            "moderator" => UserRole::Moderator,
            "accountant" => UserRole::Accountant,
            "viewer" => UserRole::Viewer,
            other => UserRole::Unknown(other.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            UserRole::Admin => "admin",
            UserRole::Moderator => "moderator",
            UserRole::Accountant => "accountant",
            UserRole::Viewer => "viewer",
            UserRole::Unknown(s) => s.as_str(),
        }
    }

    pub fn is_admin(&self) -> bool {
        matches!(self, UserRole::Admin)
    }
}

/// Represents the authenticated session state
#[derive(Default)]
pub struct AuthState {
    pub auth_token: Option<String>,
    pub user_id: Option<String>,
    pub role: Option<UserRole>,
    pub decoded_username: Option<String>,
}

impl AuthState {
    pub fn new() -> Self {
        Self::default()
    }
}

pub fn default_view_for_role(role: Option<&UserRole>) -> AppView {
    match role {
        Some(role) if role.is_admin() => AppView::Admin,
        Some(_) => AppView::NonAdmin,
        None => AppView::Login,
    }
}

pub fn normalize_view_for_role(view: &AppView, role: Option<&UserRole>) -> AppView {
    match view {
        AppView::Intro | AppView::Login | AppView::Register | AppView::Scratch => view.clone(),
        AppView::Admin
        | AppView::AddValidation { .. }
        | AppView::AddValidationSet { .. }
        | AppView::AddValidationRule { .. }
        | AppView::AddValidationRulePicker { .. }
        | AppView::AddTable { .. }
        | AppView::AddLogic { .. }
        | AppView::Import { .. }
        | AppView::Export { .. } => match role {
            Some(role) if role.is_admin() => view.clone(),
            Some(_) => AppView::NonAdmin,
            None => AppView::Login,
        },
        AppView::NonAdmin => match role {
            Some(role) if role.is_admin() => AppView::Admin,
            Some(_) => AppView::NonAdmin,
            None => AppView::Login,
        },
        AppView::Print { context } => {
            if role.is_some() {
                AppView::Print {
                    context: context.clone(),
                }
            } else {
                AppView::Login
            }
        }
        AppView::PrintPreview { data } => {
            if role.is_some() {
                AppView::PrintPreview { data: data.clone() }
            } else {
                AppView::Login
            }
        }
        AppView::Form(path) => {
            if role.is_some() {
                AppView::Form(path.clone())
            } else {
                AppView::Login
            }
        }
        AppView::FormBuffer { path, key } => {
            if role.is_some() {
                AppView::FormBuffer {
                    path: path.clone(),
                    key: *key,
                }
            } else {
                AppView::Login
            }
        }
    }
}
