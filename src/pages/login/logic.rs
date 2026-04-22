// src/pages/login/logic.rs

use crate::config::storage::storage::{save_auth_data, StoredAuthData};
use crate::dialog::state::DialogData;
use crate::focus_manager::FocusIntent;
use crate::pages::login::LoginFormState;
use crate::services::auth::AuthClient;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::pages::auth::UserRole;
use crate::ui::handlers::context::DialogPurpose;
use canvas::DataProvider;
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
    orchestrator: &mut crate::action_engine::orchestrator::logic::InputOrchestrator,
) -> bool {
    match result {
        LoginResult::Success(response) => {
            app_state.auth_state.auth_token = Some(response.access_token.clone());
            app_state.auth_state.user_id = Some(response.user_id.clone());
            app_state.auth_state.role = Some(UserRole::from_str(&response.role));
            app_state.auth_state.decoded_username = Some(response.username.clone());

            let data_to_store = StoredAuthData {
                access_token: response.access_token.clone(),
                user_id: response.user_id.clone(),
                role: response.role.clone(),
                username: response.username.clone(),
                selected_profile: None,
            };
            if let Err(e) = save_auth_data(&data_to_store) {
                error!("Failed to save auth data to file: {}", e);
            }

            let success_message = format!(
                "Login Successful!\n\nUsername: {}\nUser ID: {}\nRole: {}",
                response.username, response.user_id, response.role
            );
            orchestrator.apply_focus_intent(FocusIntent::UpdateDialog(DialogData {
                title: "Login Success".to_string(),
                message: success_message.clone(),
                buttons: vec!["Menu".to_string(), "Exit".to_string()],
                purpose: Some(DialogPurpose::LoginSuccess),
                is_loading: false,
            }));
            info!(message = %success_message, "Login successful");
        }
        LoginResult::Failure(err_msg) | LoginResult::ConnectionError(err_msg) => {
            orchestrator.apply_focus_intent(FocusIntent::UpdateDialog(DialogData {
                title: "Login Failed".to_string(),
                message: err_msg.clone(),
                buttons: vec!["OK".to_string()],
                purpose: Some(DialogPurpose::LoginFailed),
                is_loading: false,
            }));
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
    orchestrator: &mut crate::action_engine::orchestrator::logic::InputOrchestrator,
) {
    orchestrator.apply_focus_intent(FocusIntent::ShowLoading {
        title: "Authentication".to_string(),
        message: "Connecting to server...".to_string(),
    });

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
