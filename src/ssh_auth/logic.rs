use super::state::{Fields, Operation, SshPage};
use crate::{
    buffer::{BufferState, PaneEditors},
    focus_manager::{ClientFocusManager, FocusManagerExt},
    navigation::{Page, Router},
    services::grpc_client::GrpcClient,
    state::app::state::AppState,
};
use anyhow::Result;
use kompress_app::ssh_auth;

pub enum Outcome {
    AgentKeys(Vec<(String, String)>),
    RegisteredKeys(Vec<(String, String)>),
    Registered,
    Verified,
    Removed(bool),
    SessionEnded(String),
    Login(common::proto::kompress::auth::LoginResponse),
}

pub fn start(page: &mut SshPage, operation: Operation, focus: &mut ClientFocusManager) {
    if page.pending.is_some() {
        return;
    }
    let fields = page.editor.data_provider().clone();
    if let Err(error) = fields.validate(operation) {
        page.message = error.to_string();
        return;
    }
    let mut visible = fields.clone();
    match operation {
        Operation::LoadAgent => {
            visible.agent_keys.clear();
            visible.agent_key.clear();
        }
        Operation::LoadRegistered => {
            visible.registered_keys.clear();
            visible.registered_key.clear();
        }
        _ => {}
    }
    page.replace_fields(visible);
    page.message = "Working… approve the SSH-agent prompt if shown.".into();
    if operation == Operation::Login {
        focus.apply_client_focus_intent(crate::focus_manager::show_loading(
            "SSH-agent sign-in",
            "Approve the request in your agent if prompted.",
        ));
    }
    page.pending_operation = Some(operation);
    page.pending = Some(tokio::spawn(execute(operation, fields)));
}
async fn execute(operation: Operation, fields: Fields) -> Result<Outcome> {
    let agent = fields.agent();
    let remember = crate::connection_management::remember_choice(&fields.remember_device)?;
    match operation {
        Operation::LoadAgent => Ok(Outcome::AgentKeys(
            ssh_auth::agent::keys(&agent)
                .await?
                .keys
                .into_iter()
                .map(|key| {
                    (
                        key.fingerprint.clone(),
                        format!(
                            "{}  {}",
                            key.public_key.split_whitespace().next().unwrap_or("SSH"),
                            key.fingerprint
                        ),
                    )
                })
                .collect(),
        )),
        Operation::Login => Ok(Outcome::Login(
            crate::connection_management::ssh_login(
                fields.username.trim().into(),
                fields.agent_key,
                agent,
                remember,
            )
            .await?,
        )),
        Operation::LoadRegistered => {
            let session = crate::connection_management::session()?;
            Ok(Outcome::RegisteredKeys(
                ssh_auth::list(&session, fields.target.trim().into())
                    .await?
                    .into_iter()
                    .map(|key| (key.id, format!("{}  {}", key.label, key.fingerprint)))
                    .collect(),
            ))
        }
        Operation::Verify => {
            let session = crate::connection_management::session()?;
            ssh_auth::verify(&session, &agent, &fields.agent_key).await?;
            Ok(Outcome::Verified)
        }
        Operation::Register => {
            let session = crate::connection_management::session()?;
            ssh_auth::register(
                &session,
                &agent,
                &fields.agent_key,
                fields.label.trim().into(),
                fields.password,
            )
            .await?;
            Ok(Outcome::Registered)
        }
        Operation::Remove => {
            let session = crate::connection_management::session()?;
            let removed = ssh_auth::remove(
                &session,
                fields.registered_key,
                fields.target.trim().into(),
                fields.password,
            )
            .await;
            if session.failure().is_some() && removed.is_err() {
                return Ok(Outcome::SessionEnded(format!(
                    "Session ended. Key removal or local cleanup was not confirmed: {}",
                    removed.unwrap_err()
                )));
            }
            Ok(Outcome::Removed(removed?))
        }
    }
}

pub async fn poll(
    router: &mut Router,
    app: &mut AppState,
    grpc: &mut GrpcClient,
    focus: &mut ClientFocusManager,
    buffers: &mut BufferState,
    pane_editors: &mut PaneEditors,
) -> bool {
    let Page::SshAuth(page) = &mut router.current else {
        return false;
    };
    if !page.pending.as_ref().is_some_and(|task| task.is_finished()) {
        return false;
    }
    let Some(pending) = page.pending.take() else {
        return false;
    };
    let result = match pending.await {
        Ok(result) => result,
        Err(error) => Err(error.into()),
    };
    let operation = page.pending_operation.take();
    let mut session_ended = None;
    let mut verify_login = false;
    let mut fields = page.editor.data_provider().clone();
    match result {
        Ok(Outcome::AgentKeys(keys)) => {
            fields.agent_key.clear();
            fields.agent_keys = keys;
            page.message = if fields.agent_keys.is_empty() {
                "No supported keys. Unlock your agent and reload."
            } else {
                "Choose an Agent key from the field suggestions."
            }
            .into();
        }
        Ok(Outcome::RegisteredKeys(keys)) => {
            fields.registered_key.clear();
            fields.registered_keys = keys;
            page.message = if fields.registered_keys.is_empty() {
                "No registered keys for this account."
            } else {
                "Choose a Registered key from the field suggestions."
            }
            .into();
        }
        Ok(Outcome::Verified) => {
            page.message =
                "SSH key verified for this session. Sensitive verification lasts five minutes."
                    .into();
        }
        Ok(Outcome::Registered) => {
            fields.label.clear();
            fields.registered_key.clear();
            fields.registered_keys.clear();
            page.message = "Key registered. Load registered keys to see it.".into();
        }
        Ok(Outcome::Removed(ended)) => {
            fields.registered_key.clear();
            fields.registered_keys.clear();
            page.message = "Key removed and its sessions revoked. Reload registered keys.".into();
            if ended {
                session_ended =
                    Some("Key removed; this session has ended. Sign in again.".to_string());
            }
        }
        Ok(Outcome::SessionEnded(message)) => session_ended = Some(message),
        Ok(Outcome::Login(response)) if response.second_factor.is_some() => {
            verify_login = true;
            crate::dialog::hide_dialog(focus);
        }
        Ok(Outcome::Login(response)) => {
            use crate::pages::login::{LoginResult, apply_login_result};
            let result = async {
                grpc.set_auth_token(Some(response.access_token.clone()));
                if !response.requires_security_setup {
                    app.profile_tree = crate::table_scope::load_profile_tree(grpc).await?;
                }
                Ok::<_, anyhow::Error>(response)
            }
            .await;
            let result = match result {
                Ok(response) => LoginResult::Success(response),
                Err(error) => LoginResult::Failure(error.to_string()),
            };
            apply_login_result(result, app, focus);
            grpc.set_auth_token(app.auth_state.auth_token.clone());
            fields.username.clear();
            fields.agent_key.clear();
            page.message.clear();
        }
        Err(error) => {
            page.message = error.to_string();
            if operation == Some(Operation::Login) {
                crate::pages::login::apply_login_result(
                    crate::pages::login::LoginResult::Failure(error.to_string()),
                    app,
                    focus,
                );
            }
        }
    }
    page.replace_fields(fields);
    if verify_login {
        let (_, intent) = crate::navigation::NavigationCoordinator::navigate(
            crate::navigation::NavigationEvent::NavigateTo(crate::buffer::AppView::VerifyLogin),
            router,
            buffers,
            pane_editors,
            app,
        );
        if let Some(intent) = intent {
            focus.apply_client_focus_intent(intent);
        }
    }
    if let Some(message) = session_ended {
        let _ = crate::tui::functions::common::logout::logout(
            app,
            buffers,
            pane_editors,
            grpc.channel(),
        )
        .await;
        grpc.set_auth_token(None);
        app.selected_profile = None;
        app.table_catalog = None;
        app.interaction.command_message = message;
    }
    true
}
