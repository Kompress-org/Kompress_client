// src/tui/functions/common/login.rs
use crate::services::auth::AuthClient;
use crate::state::pages::auth::AuthState;
use crate::state::state::AppState;
use crate::state::canvas_state::CanvasState;

/// Attempts to log the user in using the provided credentials via gRPC.
/// Updates AuthState and AppState on success or failure.
pub async fn save(
    auth_state: &mut AuthState,
    auth_client: &mut AuthClient,
    app_state: &mut AppState,
) -> Result<String, Box<dyn std::error::Error>> {
    let identifier = auth_state.username.clone();
    let password = auth_state.password.clone();

    // Clear previous error/dialog state before attempting
    auth_state.error_message = None;
    app_state.ui.dialog.show_dialog = false;

    // Call the gRPC login method
    match auth_client.login(identifier, password).await {
        Ok(response) => {
            // Store authentication details on success
            auth_state.auth_token = Some(response.access_token.clone()); // Clone response fields
            auth_state.user_id = Some(response.user_id.clone());
            auth_state.role = Some(response.role.clone());
            auth_state.set_has_unsaved_changes(false); // Mark as "saved"

            // Format the successful response for the dialog
            // Note: Long tokens might make the dialog wide. Consider truncating if needed.
            let success_message = format!(
                "Login Successful!\n\n\
                 Access Token: {}\n\
                 Token Type: {}\n\
                 Expires In: {}\n\
                 User ID: {}\n\
                 Role: {}",
                response.access_token,
                response.token_type,
                response.expires_in, // Ensure this type implements Display or use .to_string()
                response.user_id,
                response.role
            );

            // Configure and show the success dialog
            app_state.ui.dialog.dialog_title = "Login Success".to_string();
            app_state.ui.dialog.dialog_message = success_message;
            app_state.ui.dialog.show_dialog = true;
            app_state.ui.dialog.dialog_button_active = true; // Make OK button active

            // Return a simple success indicator; the dialog shows details
            Ok("Login successful, details shown in dialog.".to_string())
        }
        Err(e) => {
            // Format the error message for the dialog
            let error_message = format!("{}", e);

            // Configure and show the error dialog
            app_state.ui.dialog.dialog_title = "Login Failed".to_string();
            app_state.ui.dialog.dialog_message = error_message.clone(); // Clone for return
            app_state.ui.dialog.show_dialog = true;
            app_state.ui.dialog.dialog_button_active = true; // Make OK button active

            // Keep unsaved changes true if login fails, allowing retry/revert
            auth_state.set_has_unsaved_changes(true);

            // Return the error message; the dialog also shows it
            // Using Ok here because the 'save' operation itself didn't panic,
            // even though the underlying login failed.
            Ok(format!("Login failed: {}", error_message))
        }
    }
}

/// Reverts the login form fields to empty and returns to the previous screen (Intro).
pub async fn revert(
    auth_state: &mut AuthState,
    app_state: &mut AppState,
) -> String {
    // Clear the input fields
    auth_state.username.clear();
    auth_state.password.clear();
    auth_state.error_message = None; // Clear any previous error
    auth_state.set_has_unsaved_changes(false); // Fields are cleared, no unsaved changes

    // TODO REDIRECT is now disabled
    // app_state.ui.show_login = false;
    // app_state.ui.show_intro = true;

    "Login reverted".to_string()
}

