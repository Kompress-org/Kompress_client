// src/pages/register/logic.rs

use crate::dialog::state::DialogData;
use crate::focus_manager::FocusManagerExt;
use crate::pages::register::RegisterFormState;
use crate::services::auth::AuthClient;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::ui::handlers::context::DialogPurpose;
use common::proto::komp_ac::auth::AuthResponse;
use tokio::spawn;
use tracing::{error, info};

#[derive(Debug)]
pub enum RegisterResult {
    Success(AuthResponse),
    Failure(String),
    ConnectionError(String),
}

/// Handles the result received from the registration task.
/// Returns true if a redraw is needed.
pub fn handle_registration_result(
    result: RegisterResult,
    _app_state: &mut AppState,
    register_state: &mut RegisterFormState,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) -> bool {
    match result {
        RegisterResult::Success(response) => {
            let success_message = format!(
                "{}\n\n{}: {}\n{}: {}\n{}: {}\n{}: {}\n{}: {}\n{}: {}",
                crate::tr!("register-success-heading"),
                crate::tr!("field-user-id"),
                response.id,
                crate::tr!("field-username"),
                response.username,
                crate::tr!("field-email"),
                response.email,
                crate::tr!("field-role"),
                response.role,
                crate::tr!("field-timezone"),
                register_state.timezone(),
                crate::tr!("field-phone-country"),
                register_state.phone_country(),
            );
            orchestrator.apply_client_focus_intent(crate::focus_manager::update_dialog(
                DialogData {
                    title: crate::tr!("dialog-register-success-title"),
                    message: success_message.clone(),
                    buttons: vec![crate::tr!("common-ok")],
                    purpose: Some(DialogPurpose::RegisterSuccess),
                    is_loading: false,
                },
            ));
            info!(message = %success_message, "Registration successful");
        }
        RegisterResult::Failure(err_msg) | RegisterResult::ConnectionError(err_msg) => {
            orchestrator.apply_client_focus_intent(crate::focus_manager::update_dialog(
                DialogData {
                    title: crate::tr!("dialog-register-failed-title"),
                    message: err_msg.clone(),
                    buttons: vec![crate::tr!("common-ok")],
                    purpose: Some(DialogPurpose::RegisterFailed),
                    is_loading: false,
                },
            ));
            register_state.set_error_message(Some(err_msg.clone()));
            error!(error = %err_msg, "Registration failed/connection error");
        }
    }
    register_state.set_has_unsaved_changes(false);
    true
}

/// THE BRAIN'S INSTRUCTIONS:
/// The Executor calls this and gives it all the global tools it needs.
#[allow(clippy::too_many_arguments)]
pub fn handle_register_side_effect(
    u: String,
    e: String,
    p: String,
    pc: String,
    r: String,
    timezone: String,
    phone_country: String,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-registering-title"),
        crate::tr!("loading-please-wait"),
    ));

    let channel = grpc.channel();
    let sender = state.interaction.register_result_sender.clone();

    let un = u.clone();
    let em = e.clone();
    let pw = p.clone();
    let pwc = pc.clone();
    let rl = r.clone();

    spawn(async move {
        if let Ok(mut client) = AuthClient::with_channel(channel).await {
            let password_opt = if pw.is_empty() { None } else { Some(pw) };
            let password_conf_opt = if pwc.is_empty() { None } else { Some(pwc) };
            let role_opt = if rl.is_empty() { None } else { Some(rl) };

            let res = client
                .register(
                    un.clone(),
                    em,
                    password_opt,
                    password_conf_opt,
                    role_opt,
                    timezone,
                    phone_country,
                )
                .await;

            let outcome = match res {
                Ok(resp) => RegisterResult::Success(resp),
                Err(e) => RegisterResult::Failure(e.to_string()),
            };

            let _ = sender.send(outcome).await;
        }
    });
}
