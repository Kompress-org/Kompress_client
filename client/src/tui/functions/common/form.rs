// src/tui/functions/common/form.rs

use crate::services::grpc_client::GrpcClient;
use crate::state::pages::form::FormState;
use anyhow::{Context, Result}; // Added Context
use std::collections::HashMap; // NEW

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    NoChange,
    UpdatedExisting,
    CreatedNew(i64), // Keep the ID
}

// MODIFIED save function
pub async fn save(
    form_state: &mut FormState,
    grpc_client: &mut GrpcClient,
) -> Result<SaveOutcome> {
    if !form_state.has_unsaved_changes {
        return Ok(SaveOutcome::NoChange);
    }

    let data_map: HashMap<String, String> = form_state.fields.iter()
        .zip(form_state.values.iter())
        .map(|(field_def, value)| (field_def.data_key.clone(), value.clone()))
        .collect();

    let outcome: SaveOutcome;

    let is_new_entry = form_state.id == 0 || (form_state.total_count > 0 && form_state.current_position > form_state.total_count) || (form_state.total_count == 0 && form_state.current_position == 1) ;


    if is_new_entry {
        let response = grpc_client
            .post_table_data(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                data_map,
            )
            .await
            .context("Failed to post new table data")?;

        if response.success {
            form_state.id = response.inserted_id;
            // After creating a new entry, total_count increases, and current_position becomes this new total_count
            form_state.total_count += 1;
            form_state.current_position = form_state.total_count;
            outcome = SaveOutcome::CreatedNew(response.inserted_id);
        } else {
            return Err(anyhow::anyhow!(
                "Server failed to insert data: {}",
                response.message
            ));
        }
    } else {
        // This assumes form_state.id is valid for an existing record
        if form_state.id == 0 {
            return Err(anyhow::anyhow!(
                "Cannot update record: ID is 0, but not classified as new entry."
            ));
        }
        let response = grpc_client
            .put_table_data(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                form_state.id,
                data_map,
            )
            .await
            .context("Failed to put (update) table data")?;

        if response.success {
            outcome = SaveOutcome::UpdatedExisting;
        } else {
            return Err(anyhow::anyhow!(
                "Server failed to update data: {}",
                response.message
            ));
        }
    }

    form_state.has_unsaved_changes = false;
    Ok(outcome)
}

pub async fn revert(
    form_state: &mut FormState, // Takes &mut FormState to update it
    grpc_client: &mut GrpcClient,
) -> Result<String> {
    if form_state.id == 0 || (form_state.total_count > 0 && form_state.current_position > form_state.total_count) || (form_state.total_count == 0 && form_state.current_position == 1) {
        let old_total_count = form_state.total_count; // Preserve for correct new position
        form_state.reset_to_empty(); // reset_to_empty will clear values and set id=0
        form_state.total_count = old_total_count; // Restore total_count
        if form_state.total_count > 0 { // Correctly set current_position for new
             form_state.current_position = form_state.total_count + 1;
        } else {
             form_state.current_position = 1;
        }
        return Ok("New entry cleared".to_string());
    }

    if form_state.current_position == 0 || form_state.current_position > form_state.total_count {
        if form_state.total_count > 0 {
            form_state.current_position = 1;
        } else {
            // No records to revert to, effectively a new entry state.
            form_state.reset_to_empty();
            return Ok("No saved data to revert to; form cleared.".to_string());
        }
    }

    let response = grpc_client
        .get_table_data_by_position(
            form_state.profile_name.clone(),
            form_state.table_name.clone(),
            form_state.current_position as i32,
        )
        .await
        .context(format!(
            "Failed to get table data by position {} for table {}.{}",
            form_state.current_position,
            form_state.profile_name,
            form_state.table_name
        ))?;

    // FIX: Pass the current position as the second argument
    form_state.update_from_response(&response.data, form_state.current_position);
    Ok("Changes discarded, reloaded last saved version".to_string())
}

