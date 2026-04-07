// src/pages/admin_panel/add_logic/loader.rs
use anyhow::{Context, Result};
use tracing::{error, info, warn};

use crate::navigation::{Page, Router};
use crate::pages::admin_panel::add_logic::state::AddLogicFormState;
use crate::services::grpc_client::GrpcClient;
use crate::services::ui_service::UiService;
use crate::state::app::state::AppState;

/// Process pending table structure fetch for AddLogic page.
/// Returns true if UI needs a redraw.
pub async fn process_pending_table_structure_fetch(
    app_state: &mut AppState,
    router: &mut Router,
    grpc_client: &mut GrpcClient,
    command_message: &mut String,
) -> Result<bool> {
    let mut needs_redraw = false;

    if let Some((profile_name, table_name)) = app_state.pending_table_structure_fetch.take() {
        if let Page::AddLogic(page) = &mut router.current {
            if page.profile_name() == profile_name
                && page.selected_table_name().map(|s| s.as_str()) == Some(table_name.as_str())
            {
                info!(
                    "Fetching table structure for {}.{}",
                    profile_name, table_name
                );

                let fetch_message = UiService::initialize_add_logic_table_data(
                    grpc_client,
                    &mut page.state, // keep state here, UiService expects AddLogicState
                    &app_state.profile_tree,
                )
                .await
                .unwrap_or_else(|e| {
                    error!(
                        "Error initializing add_logic_table_data for {}.{}: {}",
                        profile_name, table_name, e
                    );
                    format!("Error fetching table structure: {}", e)
                });

                if !fetch_message.contains("Error") && !fetch_message.contains("Warning") {
                    info!("{}", fetch_message);
                } else {
                    *command_message = fetch_message;
                }

                // 🔑 Rebuild FormEditor with updated state (so suggestions work)
                page.editor = canvas::FormEditor::new(page.state.clone());

                needs_redraw = true;
            } else {
                error!(
                    "Mismatch in pending_table_structure_fetch: app_state wants {}.{}, \
                     but AddLogic state is for {}.{:?}",
                    profile_name,
                    table_name,
                    page.profile_name(),
                    page.selected_table_name()
                );
            }
        } else {
            warn!(
                "Pending table structure fetch for {}.{} but AddLogic view is not active. Ignored.",
                profile_name, table_name
            );
        }
    }

    Ok(needs_redraw)
}

/// If the AddLogic page is awaiting columns for a selected table in the script editor,
/// fetch them and update the state. Returns true if UI needs a redraw.
pub async fn maybe_fetch_columns_for_awaiting_table(
    grpc_client: &mut GrpcClient,
    page: &mut AddLogicFormState,
    command_message: &mut String,
) -> Result<bool> {
    if let Some(table_name) = page
        .state
        .script_editor_awaiting_column_autocomplete
        .clone()
    {
        let profile_name = page.state.profile_name.clone();

        info!(
            "Fetching columns for table selection: {}.{}",
            profile_name, table_name
        );
        match UiService::fetch_columns_for_table(grpc_client, &profile_name, &table_name).await {
            Ok(columns) => {
                page.state
                    .set_columns_for_table_autocomplete(columns.clone());
                info!(
                    "Loaded {} columns for table '{}'",
                    columns.len(),
                    table_name
                );
                *command_message = format!("Columns for '{}' loaded. Select a column.", table_name);
            }
            Err(e) => {
                error!(
                    "Failed to fetch columns for {}.{}: {}",
                    profile_name, table_name, e
                );
                page.state.script_editor_awaiting_column_autocomplete = None;
                page.state.deactivate_script_editor_autocomplete();
                *command_message = format!("Error loading columns for '{}': {}", table_name, e);
            }
        }
        return Ok(true);
    }

    Ok(false)
}
