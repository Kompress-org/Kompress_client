// src/tui/functions/common/logout.rs
use crate::buffer::state::{AppView, BufferState};
use crate::config::storage::delete_auth_data;
use crate::state::app::state::AppState;
use tracing::{error, info};

pub fn logout(app_state: &mut AppState, buffer_state: &mut BufferState) -> String {
    // Clear auth state in memory
    app_state.auth_state.auth_token = None;
    app_state.auth_state.user_id = None;
    app_state.auth_state.role = None;
    app_state.auth_state.permissions = Default::default();
    app_state.auth_state.decoded_username = None;
    app_state.auth_state.timezone = None;
    app_state.auth_state.phone_country = None;

    // Delete stored auth data
    if let Err(e) = delete_auth_data() {
        error!("Failed to delete stored auth data: {}", e);
    }

    // Navigate to intro screen
    buffer_state.history = vec![AppView::Intro];
    buffer_state.active_index = 0;

    info!("User logged out successfully.");
    crate::tr!("status-logged-out")
}
