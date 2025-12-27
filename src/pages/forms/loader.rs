// src/pages/forms/loader.rs
use anyhow::{Context, Result};
use crate::{
    state::app::state::AppState,
    services::grpc_client::GrpcClient,
    services::ui_service::UiService,
    config::binds::Config,
    pages::forms::FormState,
};
use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::focus_manager::Focusable;
use crate::focus_manager::FocusIntent;
use tracing::info;

pub async fn ensure_form_loaded_and_count(
    grpc_client: &mut GrpcClient,
    app_state: &mut AppState,
    config: &Config,
    orchestrator: &mut InputOrchestrator,
    profile: &str,
    table: &str,
) -> Result<()> {
    let path = format!("{}/{}", profile, table);

    info!("Loading form for {}/{} ...", profile, table);
    let form_state = UiService::load_table_view(grpc_client, app_state, profile, table)
        .await
        .context(format!(
                "Failed to load form definition for {}.{}",
                profile, table
        ))?;

    #[cfg(feature = "ui-debug")]
    {
        use tracing::info;
        info!(
            "Form loader got FormState: id={} total={} fields={}",
            form_state.id,
            form_state.total_count,
            form_state.fields.len()
        );
        for (i, f) in form_state.fields.iter().enumerate() {
            info!(
                "  FORMSTATE FIELD[{}]: key='{}', display='{}', is_link={}, link_target={:?}",
                i, f.data_key, f.display_name, f.is_link, f.link_target_table
            );
        }
    }

    info!("Inserting FormState into editor: {}/{}", profile, table);
    app_state.ensure_form_editor(&path, config, || form_state.clone());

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
        orchestrator.apply_focus_intent(FocusIntent::RegisterPage(form_state.focus_targets()));
    }

    Ok(())
}
