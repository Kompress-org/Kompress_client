// src/pages/forms/loader.rs
use anyhow::{Context, Result};
use crate::{
    state::app::state::AppState,
    services::grpc_client::GrpcClient,
    services::ui_service::UiService, // ✅ import UiService
    config::binds::Config,
    pages::forms::FormState,
};

pub async fn ensure_form_loaded_and_count(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    config: &Config,
    profile: &str,
    table: &str,
) -> Result<()> {
    let path = format!("{}/{}", profile, table);

    app_state.ensure_form_editor(&path, config, || {
        FormState::new(profile.to_string(), table.to_string(), vec![])
    });

    if let Some(form_state) = app_state.form_state_for_path(&path) {
        UiService::fetch_and_set_table_count(grpc_client, form_state)
            .await
            .context("Failed to fetch table count")?;

        if form_state.total_count > 0 {
            UiService::load_table_data_by_position(grpc_client, form_state)
                .await
                .context("Failed to load table data")?;
        } else {
            form_state.reset_to_empty();
        }
    }

    Ok(())
}
