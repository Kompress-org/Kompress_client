// src/config/storage/storage.rs
use crate::state::pages::auth::AuthState;
use crate::components::PaneLayoutStore;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use tracing::{error, info};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

pub const APP_NAME: &str = "komp_ac_client";
pub const TOKEN_FILE_NAME: &str = "auth.token";
pub const PANE_LAYOUT_FILE_NAME: &str = "pane-layouts.json";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct StoredPermission {
    pub resource: String,
    pub action: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct StoredAuthData {
    pub access_token: String,
    pub user_id: String,
    pub role: String,
    pub username: String,
    #[serde(default)]
    pub permissions: Vec<StoredPermission>,
    #[serde(default)]
    pub selected_profile: Option<String>,
}

pub fn get_token_storage_path() -> Result<PathBuf> {
    get_state_storage_path(TOKEN_FILE_NAME)
}

fn get_state_storage_path(file_name: &str) -> Result<PathBuf> {
    let state_dir = dirs::state_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join(".local").join("state")))
        .ok_or_else(|| anyhow::anyhow!("Could not determine state directory"))?;

    let app_state_dir = state_dir.join(APP_NAME);
    fs::create_dir_all(&app_state_dir).with_context(|| {
        format!(
            "Failed to create app state directory at {:?}",
            app_state_dir
        )
    })?;

    Ok(app_state_dir.join(file_name))
}

pub fn load_pane_layouts() -> Result<PaneLayoutStore> {
    let path = get_state_storage_path(PANE_LAYOUT_FILE_NAME)?;
    if !path.exists() {
        return Ok(PaneLayoutStore::default());
    }
    let data = fs::read_to_string(&path)
        .with_context(|| format!("Failed to read pane layouts at {:?}", path))?;
    if data.trim().is_empty() {
        return Ok(PaneLayoutStore::default());
    }
    serde_json::from_str(&data)
        .with_context(|| format!("Failed to parse pane layouts at {:?}", path))
}

pub fn save_pane_layouts(layouts: &PaneLayoutStore) -> Result<()> {
    let path = get_state_storage_path(PANE_LAYOUT_FILE_NAME)?;
    let data = serde_json::to_vec_pretty(layouts).context("Failed to serialize pane layouts")?;
    let mut file = File::create(&path)
        .with_context(|| format!("Failed to create pane layout file at {:?}", path))?;
    file.write_all(&data)
        .context("Failed to write pane layouts")?;
    Ok(())
}

pub fn save_auth_data(data: &StoredAuthData) -> Result<()> {
    let path = get_token_storage_path()?;

    let json_data = serde_json::to_string(data).context("Failed to serialize auth data")?;

    let mut file = File::create(&path)
        .with_context(|| format!("Failed to create token file at {:?}", path))?;

    file.write_all(json_data.as_bytes())
        .context("Failed to write token data to file")?;

    // Set file permissions to 600 (owner read/write only) on Unix
    #[cfg(unix)]
    {
        file.set_permissions(std::fs::Permissions::from_mode(0o600))
            .context("Failed to set token file permissions")?;
    }

    info!("Auth data saved to {:?}", path);
    Ok(())
}

pub fn save_selected_profile(selected_profile: Option<String>) -> Result<()> {
    let Some(mut stored_auth) = load_auth_data()? else {
        info!("Skipping selected profile save because no auth data is stored yet.");
        return Ok(());
    };

    stored_auth.selected_profile = selected_profile;
    save_auth_data(&stored_auth)
}

pub fn persist_selected_profile_for_auth(
    auth_state: &AuthState,
    selected_profile: Option<String>,
) -> Result<()> {
    let should_persist_selection = auth_state.auth_token.is_some()
        && matches!(auth_state.role.as_ref(), Some(role) if !role.is_admin());

    if !should_persist_selection {
        return Ok(());
    }

    save_selected_profile(selected_profile)
}

pub fn load_auth_data() -> Result<Option<StoredAuthData>> {
    let path = get_token_storage_path()?;

    if !path.exists() {
        info!("Token file not found at {:?}", path);
        return Ok(None);
    }

    let json_data = fs::read_to_string(&path)
        .with_context(|| format!("Failed to read token file at {:?}", path))?;

    if json_data.trim().is_empty() {
        info!("Token file is empty at {:?}", path);
        return Ok(None);
    }

    match serde_json::from_str::<StoredAuthData>(&json_data) {
        Ok(data) => {
            info!("Auth data loaded from {:?}", path);
            Ok(Some(data))
        }
        Err(e) => {
            error!(
                "Failed to deserialize token data from {:?}: {}. Deleting corrupt file.",
                path, e
            );
            if let Err(del_e) = fs::remove_file(&path) {
                error!("Failed to delete corrupt token file: {}", del_e);
            }
            Ok(None)
        }
    }
}

pub fn delete_auth_data() -> Result<()> {
    let path = get_token_storage_path()?;

    if path.exists() {
        fs::remove_file(&path)
            .with_context(|| format!("Failed to delete token file at {:?}", path))?;
        info!("Token file deleted from {:?}", path);
    } else {
        info!("Token file not found for deletion at {:?}", path);
    }

    Ok(())
}
