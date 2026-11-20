// src/tui/functions/common/logout.rs
use crate::buffer::state::{AppView, BufferState, PaneEditors};
use crate::config::storage::delete_auth_data;
use crate::state::app::state::{AppState, CarryScope};
use tonic::transport::Channel;
use tracing::{error, info};

/// Logs the user out.
///
/// Clearing the token locally is not by itself a logout: the token stays valid
/// on the server until it expires, so anyone holding a copy keeps the session.
/// The server call ends this device session. Other devices remain signed in.
///
/// Local state is cleared whether or not that call succeeds. A logout that
/// leaves the user apparently signed in because the network was down is worse
/// than one whose server half has to be retried, and the token is useless here
/// once discarded.
pub async fn logout(
    app_state: &mut AppState,
    buffer_state: &mut BufferState,
    pane_editors: &mut PaneEditors,
    channel: Channel,
) -> String {
    let _ = channel;
    let revocation_failed = match crate::connection_management::logout().await {
        Ok(()) => false,
        Err(error) => {
            error!("Could not complete sign-out: {error}");
            true
        }
    };

    // Clear auth state in memory
    app_state.auth_state.auth_token = None;
    app_state.posting_templates = Default::default();
    app_state.accounting = Default::default();
    app_state.preview = Default::default();
    app_state.carry_picker = None;
    app_state.carry_scope = CarryScope::Mine;
    app_state.auth_state.user_id = None;
    app_state.auth_state.role = None;
    app_state.auth_state.decoded_username = None;
    app_state.auth_state.timezone = None;
    app_state.auth_state.phone_country = None;

    // Delete stored auth data
    if let Err(e) = delete_auth_data().await {
        error!("Failed to delete stored auth data: {}", e);
    }

    pane_editors.reset_to(buffer_state, AppView::Login);

    info!("User logged out successfully.");
    if revocation_failed {
        "Local sign-in ended; server revocation was not confirmed. Revoke this device from another session.".into()
    } else {
        crate::tr!("status-logged-out")
    }
}
