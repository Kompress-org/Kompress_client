// src/tui/functions/common/logout.rs
use crate::buffer::state::{AppView, BufferState};
use crate::config::storage::delete_auth_data;
use crate::services::auth::AuthClient;
use crate::state::app::state::AppState;
use tonic::transport::Channel;
use tracing::{error, info};

/// Logs the user out.
///
/// Clearing the token locally is not by itself a logout: the token stays valid
/// on the server until it expires, so anyone holding a copy keeps the session.
/// The server call is what actually ends it, by bumping the user's session epoch
/// and with it every token issued on any device.
///
/// Local state is cleared whether or not that call succeeds. A logout that
/// leaves the user apparently signed in because the network was down is worse
/// than one whose server half has to be retried, and the token is useless here
/// once discarded.
pub async fn logout(
    app_state: &mut AppState,
    buffer_state: &mut BufferState,
    channel: Channel,
) -> String {
    if let Some(token) = app_state.auth_state.auth_token.clone() {
        match AuthClient::with_channel(channel).await {
            Ok(mut client) => {
                if let Err(e) = client.logout(&token).await {
                    error!("Failed to revoke the session on the server: {}", e);
                }
            }
            Err(e) => error!("Failed to reach the auth service to revoke the session: {}", e),
        }
    }

    // Clear auth state in memory
    app_state.auth_state.auth_token = None;
    app_state.accounting = Default::default();
    app_state.preview = Default::default();
    app_state.auth_state.user_id = None;
    app_state.auth_state.role = None;
    app_state.auth_state.decoded_username = None;
    app_state.auth_state.timezone = None;
    app_state.auth_state.phone_country = None;

    // Delete stored auth data
    if let Err(e) = delete_auth_data() {
        error!("Failed to delete stored auth data: {}", e);
    }

    buffer_state.reset_to(AppView::Login);

    info!("User logged out successfully.");
    crate::tr!("status-logged-out")
}
