// src/state/pages/auth.rs

use crate::buffer::AppView;

/// Strongly typed user roles. Only the structural roles are named: every data
/// role is created by an admin at runtime, so the client cannot know them
/// ahead of time and treats them all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserRole {
    Superadmin,
    Admin,
    /// Any data role, including the seeded `guest` and `accountant`.
    Data(String),
}

impl UserRole {
    pub fn map_from_string(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "superadmin" => UserRole::Superadmin,
            "admin" => UserRole::Admin,
            other => UserRole::Data(other.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            UserRole::Superadmin => "superadmin",
            UserRole::Admin => "admin",
            UserRole::Data(role) => role.as_str(),
        }
    }

    /// Structural roles use the administration workspace; runtime data roles
    /// use the data-entry workspace. Authorization remains server-enforced.
    pub fn is_admin(&self) -> bool {
        matches!(self, UserRole::Superadmin | UserRole::Admin)
    }
}

/// Represents the authenticated session state
#[derive(Default)]
pub struct AuthState {
    pub auth_token: Option<String>,
    pub user_id: Option<String>,
    pub role: Option<UserRole>,
    pub decoded_username: Option<String>,
    pub timezone: Option<String>,
    pub phone_country: Option<String>,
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
        AppView::Connections if role.is_none() => AppView::Connections,
        AppView::Connections => default_view_for_role(role),
        AppView::Welcome
        | AppView::Intro
        | AppView::Auth
        | AppView::Login
        | AppView::Register
        | AppView::Keybindings
        | AppView::Scratch => view.clone(),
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
        AppView::SshLogin => AppView::SshLogin,
        AppView::VerifyLogin => AppView::VerifyLogin,
        AppView::Security => {
            if role.is_some() {
                AppView::Security
            } else {
                AppView::Login
            }
        }
        AppView::SshKeys => {
            if role.is_some() {
                AppView::SshKeys
            } else {
                AppView::Login
            }
        }
        AppView::ChangePassword => {
            if role.is_some() {
                AppView::ChangePassword
            } else {
                AppView::Login
            }
        }
        AppView::ResetPassword => match role {
            Some(role) if role.is_admin() => AppView::ResetPassword,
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
        AppView::Preview { .. } | AppView::Accounting { .. } | AppView::PostingTemplates { .. } | AppView::PostingTemplate { .. } | AppView::RateChoice { .. } => {
            if role.is_some() {
                view.clone()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_role_uses_data_entry_view() {
        let role = UserRole::Data("guest".to_string());

        assert_eq!(
            normalize_view_for_role(&AppView::Admin, Some(&role)),
            AppView::NonAdmin
        );
    }

    #[test]
    fn admin_uses_administration_view() {
        assert_eq!(
            normalize_view_for_role(&AppView::NonAdmin, Some(&UserRole::Admin)),
            AppView::Admin
        );
    }

    #[test]
    fn unauthenticated_user_cannot_open_protected_view() {
        assert_eq!(
            normalize_view_for_role(&AppView::Admin, None),
            AppView::Login
        );
    }

    #[test]
    fn welcome_and_home_are_available_without_sign_in() {
        assert_eq!(
            normalize_view_for_role(&AppView::Welcome, None),
            AppView::Welcome
        );
        assert_eq!(
            normalize_view_for_role(&AppView::Intro, None),
            AppView::Intro
        );
    }

    #[test]
    fn only_structural_roles_can_open_password_reset() {
        assert_eq!(
            normalize_view_for_role(&AppView::ResetPassword, Some(&UserRole::Admin)),
            AppView::ResetPassword
        );
        assert_eq!(
            normalize_view_for_role(
                &AppView::ResetPassword,
                Some(&UserRole::Data("accountant".to_string()))
            ),
            AppView::NonAdmin
        );
        assert_eq!(
            normalize_view_for_role(&AppView::ResetPassword, None),
            AppView::Login
        );
    }
}
