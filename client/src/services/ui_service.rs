// src/services/ui_service.rs

use crate::services::grpc_client::GrpcClient;
use crate::state::pages::form::FormState;
use crate::tui::functions::common::form::SaveOutcome;
use crate::state::pages::add_logic::AddLogicState;
use crate::state::app::state::AppState;
use anyhow::{Context, Result};

pub struct UiService;

impl UiService {
    pub async fn initialize_add_logic_table_data(
        grpc_client: &mut GrpcClient,
        add_logic_state: &mut AddLogicState,
        profile_tree: &common::proto::multieko2::table_definition::ProfileTreeResponse,
    ) -> Result<String> {
        let profile_name_clone_opt = Some(add_logic_state.profile_name.clone());
        let table_name_opt_clone = add_logic_state.selected_table_name.clone();

        // Collect table names from SAME profile only
        let same_profile_table_names: Vec<String> = profile_tree.profiles
            .iter()
            .find(|profile| profile.name == add_logic_state.profile_name)
            .map(|profile| profile.tables.iter().map(|table| table.name.clone()).collect())
            .unwrap_or_default();

        // Set same profile table names for autocomplete
        add_logic_state.set_same_profile_table_names(same_profile_table_names.clone());

        if let (Some(profile_name_clone), Some(table_name_clone)) = (profile_name_clone_opt, table_name_opt_clone) {
            match grpc_client.get_table_structure(profile_name_clone.clone(), table_name_clone.clone()).await {
                Ok(response) => {
                    let column_names: Vec<String> = response.columns
                        .into_iter()
                        .map(|col| col.name)
                        .collect();

                    add_logic_state.set_table_columns(column_names.clone());

                    Ok(format!(
                        "Loaded {} columns for table '{}' and {} tables from profile '{}'",
                        column_names.len(),
                        table_name_clone,
                        same_profile_table_names.len(),
                        add_logic_state.profile_name
                    ))
                }
                Err(e) => {
                    tracing::warn!(
                        "Failed to fetch table structure for {}.{}: {}",
                        profile_name_clone,
                        table_name_clone,
                        e
                    );
                    Ok(format!(
                        "Warning: Could not load table structure for '{}'. Autocomplete will use {} tables from profile '{}'.",
                        table_name_clone,
                        same_profile_table_names.len(),
                        add_logic_state.profile_name
                    ))
                }
            }
        } else {
            Ok(format!(
                "No table selected for Add Logic. Loaded {} tables from profile '{}' for autocomplete.",
                same_profile_table_names.len(),
                add_logic_state.profile_name
            ))
        }
    }

    /// Fetches columns for a specific table (used for table.column autocomplete)
    pub async fn fetch_columns_for_table(
        grpc_client: &mut GrpcClient,
        profile_name: &str,
        table_name: &str,
    ) -> Result<Vec<String>> {
        match grpc_client.get_table_structure(profile_name.to_string(), table_name.to_string()).await {
            Ok(response) => {
                let column_names: Vec<String> = response.columns
                    .into_iter()
                    .map(|col| col.name)
                    .collect();
                Ok(column_names)
            }
            Err(e) => {
                tracing::warn!("Failed to fetch columns for {}.{}: {}", profile_name, table_name, e);
                Err(e.into())
            }
        }
    }
    
    // MODIFIED: To set initial view table in AppState and return initial column names
    pub async fn initialize_app_state_and_form(
        grpc_client: &mut GrpcClient,
        app_state: &mut AppState,
        // Returns (initial_profile, initial_table, initial_columns)
    ) -> Result<(String, String, Vec<String>)> {
        let profile_tree = grpc_client
            .get_profile_tree()
            .await
            .context("Failed to get profile tree")?;
        app_state.profile_tree = profile_tree;

        // Determine initial table to load (e.g., first table of first profile, or a default)
        // For now, let's hardcode a default for simplicity, but this should be more dynamic
        let initial_profile_name = app_state
            .profile_tree
            .profiles
            .first()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "default".to_string());

        let initial_table_name = app_state
            .profile_tree
            .profiles
            .first()
            .and_then(|p| p.tables.first().map(|t| t.name.clone()))
            .unwrap_or_else(|| "2025_company_data1".to_string()); // Fallback if no tables

        app_state.set_current_view_table(
            initial_profile_name.clone(),
            initial_table_name.clone(),
        );

        let table_structure = grpc_client
            .get_table_structure(
                initial_profile_name.clone(),
                initial_table_name.clone(),
            )
            .await
            .context(format!(
                "Failed to get initial table structure for {}.{}",
                initial_profile_name, initial_table_name
            ))?;

        let column_names: Vec<String> = table_structure
            .columns
            .iter()
            .map(|col| col.name.clone())
            .collect();

        Ok((initial_profile_name, initial_table_name, column_names))
    }

    // NEW: Fetches and sets count for the current table in FormState
    pub async fn fetch_and_set_table_count(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
    ) -> Result<()> {
        let total_count = grpc_client
            .get_table_data_count(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
            )
            .await
            .context(format!(
                "Failed to get count for table {}.{}",
                form_state.profile_name, form_state.table_name
            ))?;
        form_state.total_count = total_count;

        // Set initial position: if table has items, point to first, else point to new entry
        if total_count > 0 {
            form_state.current_position = 1;
        } else {
            form_state.current_position = 1; // For a new entry in an empty table
        }
        Ok(())
    }

    // MODIFIED: Generic table data loading
    pub async fn load_table_data_by_position(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState, // Takes &mut FormState to update it
                                    // position is now read from form_state.current_position
    ) -> Result<String> {
        // Ensure current_position is valid before fetching
        if form_state.current_position == 0 || (form_state.total_count > 0 && form_state.current_position > form_state.total_count) {
             // This indicates a "new entry" state, no data to load from server.
             // The caller should handle this by calling form_state.reset_to_empty()
             // or ensuring this function isn't called for a new entry position.
             // For now, let's assume reset_to_empty was called if needed.
            form_state.reset_to_empty(); // Ensure fields are clear for new entry
            return Ok(format!(
                "New entry mode for table {}.{}",
                form_state.profile_name, form_state.table_name
            ));
        }
        if form_state.total_count == 0 && form_state.current_position == 1 {
            // Table is empty, this is the position for a new entry
            form_state.reset_to_empty();
            return Ok(format!(
                "New entry mode for empty table {}.{}",
                form_state.profile_name, form_state.table_name
            ));
        }


        match grpc_client
            .get_table_data_by_position(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                form_state.current_position as i32,
            )
            .await
        {
            Ok(response) => {
                form_state.update_from_response(&response.data);
                // ID, values, current_field, current_cursor_pos, has_unsaved_changes are set by update_from_response
                Ok(format!(
                    "Loaded entry {}/{} for table {}.{}",
                    form_state.current_position,
                    form_state.total_count,
                    form_state.profile_name,
                    form_state.table_name
                ))
            }
            Err(e) => {
                // If loading fails (e.g., record deleted, network error), what should happen?
                // Maybe reset to a new entry state or show an error and keep current data.
                // For now, log error and return error message.
                tracing::error!(
                    "Error loading entry {} for table {}.{}: {}",
                    form_state.current_position,
                    form_state.profile_name,
                    form_state.table_name,
                    e
                );
                // Potentially clear form or revert to a safe state
                // form_state.reset_to_empty();
                Err(anyhow::anyhow!(
                    "Error loading entry {}: {}",
                    form_state.current_position,
                    e
                ))
            }
        }
    }

    // MODIFIED: To work with FormState's count and position
    pub async fn handle_save_outcome(
        save_outcome: SaveOutcome,
        _grpc_client: &mut GrpcClient, // May not be needed if count is fetched separately
        _app_state: &mut AppState,     // May not be needed directly
        form_state: &mut FormState,
    ) -> Result<()> {
        match save_outcome {
            SaveOutcome::CreatedNew(new_id) => {
                // form_state.total_count and form_state.current_position should have been updated
                // by the `save` function itself.
                // Ensure form_state.id is set.
                form_state.id = new_id;
                // Potentially, re-fetch count to be absolutely sure, but save should be authoritative.
                // UiService::fetch_and_set_table_count(grpc_client, form_state).await?;
            }
            SaveOutcome::UpdatedExisting | SaveOutcome::NoChange => {
                // No changes to total_count or current_position needed from here.
            }
        }
        Ok(())
    }
}

