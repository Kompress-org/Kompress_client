// src/pages/login/logic.rs

use crate::dialog::state::DialogData;
use crate::focus_manager::FocusManagerExt;
use crate::pages::login::LoginFormState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::pages::auth::UserRole;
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
    if matches!(&result, LoginResult::Success(_)) {
        login_state.username_mut().clear();
        login_state.password_mut().clear();
        login_state.clear();
        login_state.editor = tui_pages::canvas::FormEditor::new(login_state.state.clone());
        login_state.set_has_unsaved_changes(false);
    }
    apply_login_result(result, app_state, orchestrator)
}

pub fn apply_login_result(
    result: LoginResult,
    app_state: &mut AppState,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) -> bool {
    match result {
        LoginResult::Success(response) => {
            let locked_account = match crate::connection_management::locked_account() {
                Ok(account) => account,
                Err(error) => return apply_login_result(LoginResult::Failure(format!("{error:#}")), app_state, orchestrator),
            };
            if locked_account.is_none() {
                app_state.posting_templates = Default::default();
                app_state.accounting = Default::default();
                app_state.preview = Default::default();
            }
            app_state.auth_state.auth_token = Some(response.access_token.clone());
            app_state.auth_state.user_id = Some(response.user_id.clone());
            app_state.auth_state.role = Some(UserRole::map_from_string(&response.role));
            app_state.auth_state.decoded_username = Some(response.username.clone());
            app_state.auth_state.timezone = Some(response.timezone.clone());
            app_state.auth_state.phone_country = Some(response.phone_country.clone());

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
            error!(error = %err_msg, "Login failed/connection error");
        }
    }

    true
}

/// THE BRAIN'S INSTRUCTIONS:
/// The Executor calls this and gives it all the global tools it needs.
pub fn handle_login_side_effect(
    u: String,
    p: String,
    remember: bool,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-authentication-title"),
        crate::tr!("loading-connecting"),
    ));

    let _ = grpc;
    let sender = state.interaction.login_result_sender.clone();

    spawn(async move {
        let outcome = match crate::connection_management::login(u, p, remember).await {
            Ok(response) => LoginResult::Success(response),
            Err(error) => LoginResult::Failure(error.to_string()),
        };
        let _ = sender.send(outcome).await;
    });
}
