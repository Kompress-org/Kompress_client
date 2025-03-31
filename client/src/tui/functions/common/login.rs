// src/tui/functions/common/login.rs
use crate::services::auth::AuthClient;
use crate::state::pages::auth::AuthState;
use crate::state::state::AppState;

pub async fn save(
    auth_state: &mut AuthState,
    auth_client: &mut AuthClient,
    app_state: &mut AppState,
) -> Result<String, Box<dyn std::error::Error>> {
    let identifier = auth_state.username.clone();
    let password = auth_state.password.clone();

    match auth_client.login(identifier, password).await {
        Ok(response) => {
            auth_state.auth_token = Some(response.access_token);
            auth_state.user_id = Some(response.user_id);
            auth_state.role = Some(response.role);
            auth_state.error_message = None;
            
            // Update app state to show main interface
            app_state.ui.show_login = false;
            app_state.ui.show_form = true;
            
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
    app_state: &mut AppState,
) -> String {
    auth_state.username.clear();
    auth_state.password.clear();
    auth_state.error_message = None;
    app_state.ui.show_login = false;
    app_state.ui.show_intro = true;
    "Login canceled".to_string()
}
