// src/pages/login/logic.rs

use crate::config::storage::storage::{StoredAuthData, StoredPermission, save_auth_data};
use crate::dialog::state::DialogData;
use crate::focus_manager::FocusManagerExt;
use crate::pages::login::LoginFormState;
use crate::services::auth::AuthClient;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::pages::auth::{PermissionSet, UserRole};
use crate::ui::handlers::context::DialogPurpose;
use common::proto::komp_ac::auth::LoginResponse;
use tokio::spawn;
use tracing::{error, info};

#[derive(Debug)]
pub enum LoginResult {
    Success(LoginResponse),
    Failure(String),
    ConnectionError(String),
}

/// Handles the result received from the login task.
/// Returns true if a redraw is needed.
pub fn handle_login_result(
    result: LoginResult,
    app_state: &mut AppState,
    login_state: &mut LoginFormState,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) -> bool {
    match result {
        LoginResult::Success(response) => {
            app_state.auth_state.auth_token = Some(response.access_token.clone());
            app_state.auth_state.user_id = Some(response.user_id.clone());
            app_state.auth_state.role = Some(UserRole::map_from_string(&response.role));
            app_state.auth_state.permissions =
                response
                    .authorization
                    .as_ref()
                    .map(|authorization| {
                        PermissionSet::from_pairs(authorization.permissions.iter().map(
                            |permission| (permission.resource.clone(), permission.action.clone()),
                        ))
                    })
                    .unwrap_or_default();
            app_state.auth_state.decoded_username = Some(response.username.clone());
            app_state.auth_state.timezone = Some(response.timezone.clone());
            app_state.auth_state.phone_country = Some(response.phone_country.clone());

            let data_to_store = StoredAuthData {
                access_token: response.access_token.clone(),
                user_id: response.user_id.clone(),
                role: response.role.clone(),
                username: response.username.clone(),
                timezone: response.timezone.clone(),
                phone_country: response.phone_country.clone(),
                permissions: app_state
                    .auth_state
                    .permissions
                    .iter()
                    .map(|(resource, action)| StoredPermission {
                        resource: resource.to_string(),
                        action: action.to_string(),
                    })
                    .collect(),
                selected_profile: None,
            };
            if let Err(e) = save_auth_data(&data_to_store) {
                error!("Failed to save auth data to file: {}", e);
            }

            let success_message = format!(
                "{}\n\n{}: {}\n{}: {}\n{}: {}",
                crate::tr!("login-success-heading"),
                crate::tr!("field-username"),
                response.username,
                crate::tr!("field-user-id"),
                response.user_id,
                crate::tr!("field-role"),
                response.role
            );
            orchestrator.apply_client_focus_intent(crate::focus_manager::update_dialog(
                DialogData {
                    title: crate::tr!("dialog-login-success-title"),
                    message: success_message.clone(),
                    buttons: vec![crate::tr!("common-menu"), crate::tr!("common-exit")],
                    purpose: Some(DialogPurpose::LoginSuccess),
                    is_loading: false,
                },
            ));
            info!(message = %success_message, "Login successful");
        }
        LoginResult::Failure(err_msg) | LoginResult::ConnectionError(err_msg) => {
            orchestrator.apply_client_focus_intent(crate::focus_manager::update_dialog(
                DialogData {
                    title: crate::tr!("dialog-login-failed-title"),
                    message: err_msg.clone(),
                    buttons: vec![crate::tr!("common-ok")],
                    purpose: Some(DialogPurpose::LoginFailed),
                    is_loading: false,
                },
            ));
            login_state.set_error_message(Some(err_msg.clone()));
            error!(error = %err_msg, "Login failed/connection error");
        }
    }

    login_state.username_mut().clear();
    login_state.password_mut().clear();
    login_state.set_has_unsaved_changes(false);

    true
}

/// THE BRAIN'S INSTRUCTIONS:
/// The Executor calls this and gives it all the global tools it needs.
pub fn handle_login_side_effect(
    u: String,
    p: String,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-authentication-title"),
        crate::tr!("loading-connecting"),
    ));

    let channel = grpc.channel();
    let sender = state.interaction.login_result_sender.clone();

    spawn(async move {
        if let Ok(mut client) = AuthClient::with_channel(channel).await {
            let res = client.login(u, p).await;

            let outcome = match res {
                Ok(resp) => LoginResult::Success(resp),
                Err(e) => LoginResult::Failure(e.to_string()),
            };

            let _ = sender.send(outcome).await;
        }
    });
}
