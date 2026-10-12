// src/pages/change_password/logic.rs

use crate::dialog::state::DialogData;
use crate::focus_manager::FocusManagerExt;
use crate::pages::change_password::{ChangePasswordFormState, PasswordOperation};
use crate::services::auth::AuthClient;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::ui::handlers::context::DialogPurpose;
use tokio::spawn;
use tracing::{error, info};

#[derive(Debug)]
pub enum ChangePasswordResult {
    Success(PasswordOperation),
    Failure(PasswordOperation, String),
}

/// Handles the result received from the change-password task.
/// Returns true if a redraw is needed.
pub fn handle_change_password_result(
    result: ChangePasswordResult,
    _app_state: &mut AppState,
    change_password_state: &mut ChangePasswordFormState,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) -> bool {
    match result {
        ChangePasswordResult::Success(operation) => {
            let (title, message) = match operation {
                PasswordOperation::ChangeOwn => (
                    crate::tr!("dialog-password-success-title"),
                    crate::tr!("password-changed-message"),
                ),
                PasswordOperation::ResetUser => (
                    crate::tr!("dialog-password-reset-success-title"),
                    crate::tr!("password-reset-message"),
                ),
            };
            orchestrator.apply_client_focus_intent(crate::focus_manager::update_dialog(
                DialogData {
                    title,
                    message,
                    buttons: vec![crate::tr!("common-ok")],
                    purpose: Some(DialogPurpose::ChangePasswordSuccess),
                    is_loading: false,
                },
            ));
            change_password_state.clear();
            info!(?operation, "Password operation completed");
        }
        ChangePasswordResult::Failure(operation, err_msg) => {
            let title = match operation {
                PasswordOperation::ChangeOwn => crate::tr!("dialog-password-failed-title"),
                PasswordOperation::ResetUser => crate::tr!("dialog-password-reset-failed-title"),
            };
            orchestrator.apply_client_focus_intent(crate::focus_manager::update_dialog(
                DialogData {
                    title,
                    message: err_msg.clone(),
                    buttons: vec![crate::tr!("common-ok")],
                    purpose: Some(DialogPurpose::ChangePasswordFailed),
                    is_loading: false,
                },
            ));
            change_password_state.clear_with_error(Some(err_msg.clone()));
            error!(?operation, error = %err_msg, "Password operation failed");
        }
    }
    true
}

/// The Executor calls this with the global tools it needs.
#[allow(clippy::too_many_arguments)]
pub fn handle_change_password_side_effect(
    auth_token: Option<String>,
    current_password: String,
    new_password: String,
    new_password_confirmation: String,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-connecting"),
        crate::tr!("loading-please-wait"),
    ));

    let channel = grpc.channel();
    let sender = state.interaction.change_password_result_sender.clone();

    spawn(async move {
        let res = match auth_token {
            Some(token) => {
                if let Ok(mut client) = AuthClient::with_channel(channel).await {
                    client
                        .change_password(
                            &token,
                            current_password,
                            new_password,
                            new_password_confirmation,
                        )
                        .await
                } else {
                    Err(anyhow::anyhow!(crate::tr!("error-auth-client-creation")))
                }
            }
            None => Err(anyhow::anyhow!(crate::tr!("error-not-authenticated"))),
        };

        let outcome = match res {
            Ok(_) => ChangePasswordResult::Success(PasswordOperation::ChangeOwn),
            Err(e) => ChangePasswordResult::Failure(PasswordOperation::ChangeOwn, e.to_string()),
        };
        let _ = sender.send(outcome).await;
    });
}

#[allow(clippy::too_many_arguments)]
pub fn handle_reset_password_side_effect(
    auth_token: Option<String>,
    username: String,
    new_password: String,
    new_password_confirmation: String,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-connecting"),
        crate::tr!("loading-please-wait"),
    ));

    let channel = grpc.channel();
    let sender = state.interaction.change_password_result_sender.clone();
    spawn(async move {
        let result = match auth_token {
            Some(token) => match AuthClient::with_channel(channel).await {
                Ok(mut client) => {
                    client
                        .reset_user_password(
                            &token,
                            username,
                            new_password,
                            new_password_confirmation,
                        )
                        .await
                }
                Err(_) => Err(anyhow::anyhow!(crate::tr!("error-auth-client-creation"))),
            },
            None => Err(anyhow::anyhow!(crate::tr!("error-not-authenticated"))),
        };
        let outcome = match result {
            Ok(_) => ChangePasswordResult::Success(PasswordOperation::ResetUser),
            Err(error) => {
                ChangePasswordResult::Failure(PasswordOperation::ResetUser, error.to_string())
            }
        };
        let _ = sender.send(outcome).await;
    });
}
