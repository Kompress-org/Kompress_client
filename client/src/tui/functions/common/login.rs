// src/tui/functions/common/login.rs
use crate::services::auth::AuthClient;
use crate::state::pages::auth::AuthState;

pub async fn save(
    auth_state: &mut AuthState,
    auth_client: &mut AuthClient,
) -> Result<String, Box<dyn std::error::Error>> {
    let identifier = auth_state.username.clone();
    let password = auth_state.password.clone();

    match auth_client.login(identifier, password).await {
        Ok(response) => {
            auth_state.auth_token = Some(response.access_token);
            auth_state.user_id = Some(response.user_id);
            auth_state.role = Some(response.role);
            auth_state.error_message = None;
            Ok("Login successful!".to_string())
        }
        Err(e) => {
            let error_message = format!("Login failed: {}", e);
            auth_state.error_message = Some(error_message.clone());
            Ok(error_message)
        }
    }
}

pub async fn cancel(
    auth_state: &mut AuthState,
) -> String {
    auth_state.username.clear();
    auth_state.password.clear();
    auth_state.error_message = None;
    "Login canceled".to_string()
}
