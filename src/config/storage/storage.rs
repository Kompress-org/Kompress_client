// src/config/storage/storage.rs
use crate::state::pages::auth::AuthState;
use anyhow::Result;

pub const APP_NAME: &str = "kompress_client";

pub use kompress_app::session::StoredAuthData;

pub fn save_selected_profile(selected_profile: Option<String>) -> Result<()> {
    crate::connection_management::selected_profile(selected_profile)
}

pub fn persist_selected_profile_for_auth(
    auth_state: &AuthState,
    selected_profile: Option<String>,
) -> Result<()> {
    let should_persist_selection = auth_state.auth_token.is_some();

    if !should_persist_selection {
        return Ok(());
    }

    save_selected_profile(selected_profile)
}

pub fn load_auth_data() -> Result<Option<StoredAuthData>> {
    crate::connection_management::stored_auth()
}

pub async fn delete_auth_data() -> Result<()> {
    crate::connection_management::forget().await
}
