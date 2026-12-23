use anyhow::Result;
use tracing::{error, info, warn};

use crate::navigation::{Page, Router};
use crate::pages::add_logic::state::AddLogicPageState;
use crate::services::grpc_client::GrpcClient;
use crate::services::ui_service::UiService;
use crate::state::app::state::AppState;

pub async fn process_pending_table_structure_fetch(
    app_state: &mut AppState,
    router: &mut Router,
    grpc_client: &mut GrpcClient,
    command_message: &mut String,
) -> Result<bool> {
    let mut needs_redraw = false;

    if let Some((profile_name, table_name)) = app_state.pending_table_structure_fetch.take() {
        if let Page::AddLogic(page) = &mut router.current {
            if page.state().profile_name == profile_name
                && page.state().selected_table_name.as_deref() == Some(table_name.as_str())
            {
                info!(
                    "Fetching add logic table structure for {}.{}",
                    profile_name, table_name
                );

                let fetch_message = UiService::initialize_add_logic_table_data(
                    grpc_client,
                    page.state_mut(),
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

                if page.state().script_content.trim().is_empty() {
                    match grpc_client.get_table_scripts(profile_name.clone(), table_name.clone()).await {
                        Ok(response) => {
                            if let Some(script) = response.scripts.into_iter()
                                .find(|script| script.target_column == page.state().target_column)
                            {
                                if let Some(enforcement) = common::blueprint::ScriptEnforcement::from_proto(script.enforcement) {
                                    let state = page.state_mut();
                                    state.enforcement = enforcement;
                                    state.logic_name_input.clone_from(&script.target_column);
                                    state.script_content = script.script.clone();
                                    state.description_input = script.description;
                                    state.display_equation_input = script.display_equation;
                                    page.script_editor.set_text(script.script);
                                } else {
                                    *command_message = format!("Invalid script enforcement for '{}'", script.target_column);
                                }
                            } else {
                                page.state_mut().adding_formula = true;
                            }
                        }
                        Err(error) => *command_message = format!("Could not load the existing table script: {error}"),
                    }
                }

                page.sync_script_editor_context_from_state();
                needs_redraw = true;
            } else {
                error!(
                    "Mismatch in pending_table_structure_fetch: app_state wants {}.{}, \
                     but AddLogic view is for {}.{:?}",
                    profile_name,
                    table_name,
                    page.state().profile_name,
                    page.state().selected_table_name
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

pub async fn maybe_fetch_columns_for_awaiting_table(
    grpc_client: &mut GrpcClient,
    page: &mut AddLogicPageState,
    command_message: &mut String,
) -> Result<bool> {
    if let Some(table_name) = page
        .script_editor
        .data_provider()
        .awaiting_column_autocomplete()
    {
        let profile_name = page.state().profile_name.clone();

        info!(
            "Fetching columns for add logic table selection: {}.{}",
            profile_name, table_name
        );
        match UiService::fetch_columns_with_types_for_table(grpc_client, &profile_name, &table_name)
            .await
        {
            Ok(columns_with_types) => {
                let column_count = columns_with_types.len();
                page.state_mut()
                    .set_table_columns_with_types(&table_name, columns_with_types);
                page.sync_script_editor_context_from_state();
                page.script_editor.check_suggestion_trigger();
                info!("Loaded {} columns for table '{}'", column_count, table_name);
                *command_message = format!("Columns for '{}' loaded. Select a column.", table_name);
            }
            Err(e) => {
                error!(
                    "Failed to fetch columns for {}.{}: {}",
                    profile_name, table_name, e
                );
                page.script_editor
                    .data_provider()
                    .clear_awaiting_column_autocomplete();
                page.script_editor.dismiss_suggestions();
                *command_message = format!("Error loading columns for '{}': {}", table_name, e);
            }
        }
        return Ok(true);
    }

    Ok(false)
}
