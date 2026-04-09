// src/pages/register/logic.rs

use crate::buffer::state::{AppView, BufferState};
use crate::pages::register::outcome::RegisterOutcome;
use crate::pages::register::RegisterFormState;
use crate::services::auth::AuthClient;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::ui::handlers::context::DialogPurpose;
use anyhow::Context;
use common::proto::komp_ac::auth::AuthResponse;
use tokio::spawn;
use tokio::sync::mpsc;
use tracing::{error, info};

#[derive(Debug)]
pub enum RegisterResult {
    Success(AuthResponse),
    Failure(String),
    ConnectionError(String),
}

/// Clears the registration form fields.
pub async fn revert(register_state: &mut RegisterFormState, app_state: &mut AppState) -> String {
    register_state.username_mut().clear();
    register_state.email_mut().clear();
    register_state.password_mut().clear();
    register_state.password_confirmation_mut().clear();
    register_state.role_mut().clear();
    register_state.set_error_message(None);
    register_state.set_has_unsaved_changes(false);
    register_state.set_current_field(0); // Reset focus to first field
    register_state.set_current_cursor_pos(0);

    app_state.ui.dialog.hide();
    "Registration form cleared".to_string()
}

/// Clears the form and returns to the intro screen.
pub async fn back_to_login(
    register_state: &mut RegisterFormState,
    app_state: &mut AppState,
    buffer_state: &mut BufferState,
) -> String {
    // Clear fields first
    let _ = revert(register_state, app_state).await;

    // Ensure dialog is hidden
    app_state.ui.dialog.hide();

    // Navigation logic
    buffer_state.close_active_buffer();
    buffer_state.update_history(AppView::Login);

    "Returned to main menu".to_string()
}

/// Pure decision-only function: analyzes inputs and decides what action should happen next.
pub fn decide_registration_action(
    username: &str,
    password: &str,
    password_confirmation: &str,
) -> RegisterOutcome {
    let passwords_mismatch = !password.is_empty() && password != password_confirmation;

    if username.trim().is_empty() {
        RegisterOutcome::ShowDialog {
            title: "Registration Failed".to_string(),
            message: "Username cannot be empty.".to_string(),
            buttons: vec!["OK".to_string()],
            purpose: DialogPurpose::RegisterFailed,
        }
    } else if passwords_mismatch {
        RegisterOutcome::ShowDialog {
            title: "Registration Failed".to_string(),
            message: "Passwords do not match.".to_string(),
            buttons: vec!["OK".to_string()],
            purpose: DialogPurpose::RegisterFailed,
        }
    } else {
        RegisterOutcome::ShowLoading {
            title: "Registering".into(),
            message: "Please wait...".into(),
        }
    }
}

pub fn initiate_registration(
    register_state: &mut RegisterFormState,
    app_state: &mut AppState,
    mut auth_client: AuthClient,
    sender: mpsc::Sender<RegisterResult>,
) -> String {
    register_state.sync_from_editor();
    let username = register_state.username().to_string();
    let email = register_state.email().to_string();
    let password = register_state.password().to_string();
    let password_confirmation = register_state.password_confirmation().to_string();
    let role = register_state.role().to_string();

    match decide_registration_action(&username, &password, &password_confirmation) {
        RegisterOutcome::ShowDialog {
            title,
            message,
            buttons,
            purpose,
        } => {
            app_state.ui.dialog.show(&title, &message, buttons, purpose);
            message
        }
        RegisterOutcome::ShowLoading { title, message } => {
            app_state.ui.dialog.show_loading(&title, &message);

            // TODO Start async task — the side-effect part (still here for now)
            crate::pages::register::spawn_registration_task(
                username.clone(),
                email.clone(),
                password.clone(),
                password_confirmation.clone(),
                role.clone(),
                auth_client,
                sender,
            );

            "Registration initiated.".to_string()
        }
        _ => String::new(),
    }
}

pub fn spawn_registration_task(
    username: String,
    email: String,
    password: String,
    password_confirmation: String,
    role: String,
    mut auth_client: AuthClient,
    sender: mpsc::Sender<RegisterResult>,
) {
    spawn(async move {
        let password_opt = if password.is_empty() {
            None
        } else {
            Some(password)
        };
        let password_conf_opt = if password_confirmation.is_empty() {
            None
        } else {
            Some(password_confirmation)
        };
        let role_opt = if role.is_empty() { None } else { Some(role) };

        let register_outcome = match auth_client
            .register(
                username.clone(),
                email,
                password_opt,
                password_conf_opt,
                role_opt,
            )
            .await
            .with_context(|| format!("Spawned register task failed for username: {}", username))
        {
            Ok(response) => RegisterResult::Success(response),
            Err(e) => RegisterResult::Failure(format!("{}", e)),
        };

        if let Err(e) = sender.send(register_outcome).await {
            error!("Failed to send registration result: {}", e);
        }
    });
}

/// Handles the result received from the registration task.
/// Returns true if a redraw is needed.
pub fn handle_registration_result(
    result: RegisterResult,
    app_state: &mut AppState,
    register_state: &mut RegisterFormState,
) -> bool {
    match result {
        RegisterResult::Success(response) => {
            let success_message = format!(
                "Registration Successful!\n\nUser ID: {}\nUsername: {}\nEmail: {}\nRole: {}",
                response.id, response.username, response.email, response.role
            );
            app_state.ui.dialog.update_content(
                &success_message,
                vec!["OK".to_string()],
                DialogPurpose::RegisterSuccess,
            );
            info!(message = %success_message, "Registration successful");
        }
        RegisterResult::Failure(err_msg) | RegisterResult::ConnectionError(err_msg) => {
            app_state.ui.dialog.update_content(
                &err_msg,
                vec!["OK".to_string()],
                DialogPurpose::RegisterFailed,
            );
            register_state.set_error_message(Some(err_msg.clone()));
            error!(error = %err_msg, "Registration failed/connection error");
        }
    }
    register_state.set_has_unsaved_changes(false); // Clear flag after processing
    true // Request redraw as dialog content changed
}

/// THE BRAIN'S INSTRUCTIONS:
/// The Executor calls this and gives it all the global tools it needs.
pub fn handle_register_side_effect(
    u: String,
    e: String,
    p: String,
    pc: String,
    r: String,
    state: &mut AppState,
    grpc: &mut GrpcClient,
) {
    state
        .ui
        .dialog
        .show_loading("Registering", "Please wait...");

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
                .register(un.clone(), em, password_opt, password_conf_opt, role_opt)
                .await;

            let outcome = match res {
                Ok(resp) => RegisterResult::Success(resp),
                Err(e) => RegisterResult::Failure(e.to_string()),
            };

            let _ = sender.send(outcome).await;
        }
    });
}
