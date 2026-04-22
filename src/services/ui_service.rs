// src/services/ui_service.rs

use crate::pages::admin_panel::add_logic2::data::AddLogicState;
use crate::pages::forms::scripts::{
    apply_computed_field_registration, recompute_script_fields, refresh_script_context,
    compute_full_script_update, form_scripts_from_response, FormTableScript,
};
use crate::pages::forms::logic::SaveOutcome;
use crate::pages::forms::{FieldDefinition, FormState};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::utils::columns::filter_user_columns;
use anyhow::{anyhow, Context, Result};
use canvas::validation::limits::CountMode;
use common::proto::komp_ac::table_validation::CountMode as PbCountMode;
use std::sync::Arc;

pub struct UiService;

impl UiService {
    pub async fn load_table_view(
        grpc_client: &mut GrpcClient,
        app_state: &mut AppState,
        profile_name: &str,
        table_name: &str,
    ) -> Result<FormState> {
        // Fetch and Cache Schema - UNCHANGED
        let table_structure = grpc_client
            .get_table_structure(profile_name.to_string(), table_name.to_string())
            .await
            .context(format!(
                "Failed to get table structure for {}.{}",
                profile_name, table_name
            ))?;
        let cache_key = format!("{}.{}", profile_name, table_name);
        app_state
            .schema_cache
            .insert(cache_key, Arc::new(table_structure.clone()));
        tracing::info!("Schema for '{}.{}' cached.", profile_name, table_name);

        let table_scripts: Vec<FormTableScript> = grpc_client
            .get_table_scripts(profile_name.to_string(), table_name.to_string())
            .await
            .map(form_scripts_from_response)
            .unwrap_or_default();

        // Create definitions for REGULAR fields first.
        let mut fields: Vec<FieldDefinition> = table_structure
            .columns
            .iter()
            .filter(|col| {
                !col.is_primary_key
                    && col.name != "deleted"
                    && col.name != "created_at"
                    && !col.name.ends_with("_id") // Filter out ALL potential links
            })
            .map(|col| FieldDefinition {
                original_display_name: col.name.clone(),
                display_name: col.name.clone(),
                data_key: col.name.clone(),
                data_type: col.data_type.clone(),
                is_link: false,
                is_computed: false,
                link_target_table: None,
            })
            .collect();

        // Now, find and APPEND definitions for LINK fields based on the `_id` convention.
        let link_fields: Vec<FieldDefinition> = table_structure
            .columns
            .iter()
            .filter(|col| col.name.ends_with("_id")) // Find all foreign key columns
            .map(|col| {
                // The table we link to is derived from the column name.
                // e.g., "test_diacritics_id" -> "test_diacritics"
                let target_table_base = col.name.strip_suffix("_id").unwrap_or(&col.name);

                // Find the full table name from the profile tree for display.
                // e.g., "test_diacritics" -> "2025_test_diacritics"
                let full_target_table_name = app_state
                    .profile_tree
                    .profiles
                    .iter()
                    .find(|p| p.name == profile_name)
                    .and_then(|p| {
                        p.tables
                            .iter()
                            .find(|t| t.name.ends_with(target_table_base))
                    })
                    .map_or(target_table_base.to_string(), |t| t.name.clone());

                FieldDefinition {
                    original_display_name: full_target_table_name.clone(),
                    display_name: full_target_table_name.clone(),
                    data_key: col.name.clone(), // The actual FK column name
                    data_type: col.data_type.clone(),
                    is_link: true,
                    is_computed: false,
                    link_target_table: Some(full_target_table_name),
                }
            })
            .collect();

        fields.extend(link_fields);

        #[cfg(feature = "ui-debug")]
        {
            use tracing::info;
            info!(
                "UiService built {} total fields for {}.{}",
                fields.len(),
                profile_name,
                table_name
            );
            for (i, f) in fields.iter().enumerate() {
                info!(
                    "  FIELDDEF[{}]: key='{}' display='{}' is_link={}, link_target={:?}",
                    i, f.data_key, f.display_name, f.is_link, f.link_target_table
                );
            }
        }
        let mut form_state = FormState::new(
            profile_name.to_string(),
            table_name.to_string(),
            fields,
        );
        form_state.set_table_scripts(table_scripts);
        Ok(form_state)
    }

    pub async fn initialize_add_logic_table_data(
        grpc_client: &mut GrpcClient,
        add_logic_state: &mut AddLogicState,
        profile_tree: &common::proto::komp_ac::table_definition::ProfileTreeResponse,
    ) -> Result<String> {
        let profile_name_clone_opt = Some(add_logic_state.profile_name.clone());
        let table_name_opt_clone = add_logic_state.selected_table_name.clone();

        // Collect table names from SAME profile only
        let same_profile_table_names: Vec<String> = profile_tree
            .profiles
            .iter()
            .find(|profile| profile.name == add_logic_state.profile_name)
            .map(|profile| {
                profile
                    .tables
                    .iter()
                    .map(|table| table.name.clone())
                    .collect()
            })
            .unwrap_or_default();

        // Set same profile table names for autocomplete
        add_logic_state.set_same_profile_table_names(same_profile_table_names.clone());

        if let (Some(profile_name_clone), Some(table_name_clone)) =
            (profile_name_clone_opt, table_name_opt_clone)
        {
            match grpc_client
                .get_table_structure(profile_name_clone.clone(), table_name_clone.clone())
                .await
            {
                Ok(response) => {
                    let column_names: Vec<String> =
                        response.columns.into_iter().map(|col| col.name).collect();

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
        match grpc_client
            .get_table_structure(profile_name.to_string(), table_name.to_string())
            .await
        {
            Ok(response) => {
                let column_names: Vec<String> =
                    response.columns.into_iter().map(|col| col.name).collect();
                Ok(filter_user_columns(column_names))
            }
            Err(e) => {
                tracing::warn!(
                    "Failed to fetch columns for {}.{}: {}",
                    profile_name,
                    table_name,
                    e
                );
                Err(e.into())
            }
        }
    }

    // TODO REFACTOR (maybe)
    pub async fn initialize_app_state_and_form(
        grpc_client: &mut GrpcClient,
        app_state: &mut AppState,
    ) -> Result<(String, String, FormState)> {
        let profile_tree = grpc_client
            .get_profile_tree()
            .await
            .context("Failed to get profile tree")?;

        app_state.profile_tree = profile_tree;

        // Find first profile that contains tables
        let (initial_profile_name, initial_table_name) = app_state
            .profile_tree
            .profiles
            .iter()
            .find(|profile| !profile.tables.is_empty())
            .and_then(|profile| {
                profile
                    .tables
                    .first()
                    .map(|table| (profile.name.clone(), table.name.clone()))
            })
            .ok_or_else(|| anyhow!("No profiles with tables found. Create a table first."))?;

        app_state.set_current_view_table(initial_profile_name.clone(), initial_table_name.clone());

        let form_state = Self::load_table_view(
            grpc_client,
            app_state,
            &initial_profile_name,
            &initial_table_name,
        )
        .await?;

        Ok((initial_profile_name, initial_table_name, form_state))
    }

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

        if total_count > 0 {
            form_state.current_position = total_count;
        } else {
            form_state.current_position = 1;
        }
        Ok(())
    }

    pub async fn load_table_data_by_position(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
    ) -> Result<String> {
        if form_state.current_position == 0
            || (form_state.total_count > 0 && form_state.current_position > form_state.total_count)
        {
            form_state.reset_to_empty();
            return Ok(format!(
                "New entry mode for table {}.{}",
                form_state.profile_name, form_state.table_name
            ));
        }
        if form_state.total_count == 0 && form_state.current_position == 1 {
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
                form_state.update_from_response(&response.data, form_state.current_position);
                Ok(format!(
                    "Loaded entry {}/{} for table {}.{}",
                    form_state.current_position,
                    form_state.total_count,
                    form_state.profile_name,
                    form_state.table_name
                ))
            }
            Err(e) => {
                tracing::error!(
                    "Error loading entry {} for table {}.{}: {}",
                    form_state.current_position,
                    form_state.profile_name,
                    form_state.table_name,
                    e
                );
                Err(anyhow::anyhow!(
                    "Error loading entry {}: {}",
                    form_state.current_position,
                    e
                ))
            }
        }
    }

    pub async fn handle_save_outcome(
        save_outcome: SaveOutcome,
        grpc_client: &mut GrpcClient,
        app_state: &mut AppState,
        form_state: &mut FormState,
    ) -> Result<()> {
        match save_outcome {
            SaveOutcome::CreatedNew(new_id) => {
                form_state.id = new_id;
            }
            SaveOutcome::UpdatedExisting | SaveOutcome::NoChange => {
                // No action needed
            }
        }
        Ok(())
    }

    pub async fn refresh_computed_form(
        grpc_client: &mut GrpcClient,
        editor: &mut canvas::FormEditor<FormState>,
        mark_unsaved: bool,
    ) -> Result<()> {
        if editor.data_provider().table_scripts.is_empty() {
            return Ok(());
        }

        editor.data_provider_mut().invalidate_pending_computed_recompute();
        refresh_script_context(grpc_client, editor.data_provider_mut()).await?;
        recompute_script_fields(editor.data_provider_mut(), mark_unsaved);
        apply_computed_field_registration(editor);
        Ok(())
    }

    pub fn schedule_full_computed_refresh(
        grpc_client: &GrpcClient,
        app_state: &mut AppState,
        path: &str,
    ) -> bool {
        let Some(editor) = app_state.editor_for_path(path) else {
            return false;
        };

        if editor.data_provider().table_scripts.is_empty() {
            return false;
        }

        let (version, snapshot) = {
            let form_state = editor.data_provider_mut();
            let version = form_state.next_computed_recompute_version();
            (version, form_state.clone())
        };

        let sender = app_state.interaction.computed_result_sender.clone();
        let path = path.to_string();
        let grpc_client = grpc_client.clone();

        tokio::spawn(async move {
            let update = compute_full_script_update(path, version, grpc_client, snapshot).await;
            let _ = sender.send(update);
        });

        true
    }

    pub fn recompute_computed_form_locally(
        editor: &mut canvas::FormEditor<FormState>,
        mark_unsaved: bool,
    ) {
        if editor.data_provider().table_scripts.is_empty() {
            return;
        }

        recompute_script_fields(editor.data_provider_mut(), mark_unsaved);
    }

    /// Fetch and apply "Validation 1" (character limits) rules for this form.
    pub async fn apply_validation1_for_form(
        grpc_client: &mut GrpcClient,
        app_state: &mut AppState,
        path: &str,
    ) -> Result<()> {
        let (profile, table) = path
            .split_once('/')
            .context("Invalid form path for validation")?;

        let resp = grpc_client
            .get_table_validation(profile.to_string(), table.to_string())
            .await
            .context("Failed to fetch table validation")?;

        if let Some(fs) = app_state.form_state_for_path(path) {
            let mut rules: Vec<Option<crate::pages::forms::state::CharLimitsRule>> =
                vec![None; fs.fields.len()];

            for f in resp.fields {
                if let Some(idx) = fs.fields.iter().position(|fd| fd.data_key == f.data_key) {
                    if let Some(limits) = f.limits {
                        let has_any =
                            limits.min != 0 || limits.max != 0 || limits.warn_at.is_some();
                        if has_any {
                            let cm = match PbCountMode::try_from(limits.count_mode) {
                                Ok(PbCountMode::Chars) => CountMode::Characters,
                                Ok(PbCountMode::Bytes) => CountMode::Bytes,
                                Ok(PbCountMode::DisplayWidth) => CountMode::DisplayWidth,
                                Ok(PbCountMode::Unspecified) => CountMode::Characters,
                                Err(_) => CountMode::Characters,
                            };

                            let min = if limits.min == 0 {
                                None
                            } else {
                                Some(limits.min as usize)
                            };
                            let max = if limits.max == 0 {
                                None
                            } else {
                                Some(limits.max as usize)
                            };
                            let warn_at = limits.warn_at.map(|w| w as usize);

                            rules[idx] = Some(crate::pages::forms::state::CharLimitsRule {
                                min,
                                max,
                                warn_at,
                                count_mode: cm,
                            });
                        }
                    }
                }
            }
            fs.set_character_limits_rules(rules);
        }

        if let Some(editor) = app_state.editor_for_path(path) {
            editor.set_validation_enabled(true);
        }

        Ok(())
    }
}
