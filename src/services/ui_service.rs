// src/services/ui_service.rs

use crate::pages::add_logic::data::AddLogicState;
use crate::pages::forms::logic::SaveOutcome;
use crate::pages::forms::scripts::{FormTableScript, form_scripts_from_response};
#[cfg(feature = "validation")]
use crate::pages::forms::validation::build_form_validation_set;
use crate::pages::forms::{
    ChildReferenceField, FieldDefinition, FormFilter, FormState, LoadedFormRecord,
    ReferenceDisplayFields,
};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::utils::columns::is_system_column;
use anyhow::{Context, Result, bail};
use std::sync::Arc;

pub struct UiService;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormFilterInitialPosition {
    Selected { record_id: i64, offset: u64 },
    NewEntry,
}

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

        let profile_details = grpc_client
            .get_profile_details(profile_name.to_string())
            .await
            .context(format!(
                "Failed to get logical table metadata for {}",
                profile_name
            ))?;
        let table_column_types = profile_details
            .tables
            .iter()
            .map(|table| {
                (
                    table.name.clone(),
                    table
                        .columns
                        .iter()
                        .map(|column| (column.name.clone(), column.field_type.clone()))
                        .collect::<std::collections::HashMap<_, _>>(),
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        let table_column_currencies = profile_details
            .tables
            .iter()
            .map(|table| {
                (
                    table.name.clone(),
                    table.columns.iter()
                        .filter(|column| !column.currency.is_empty())
                        .map(|column| (column.name.clone(), column.currency.clone()))
                        .collect::<std::collections::HashMap<_, _>>(),
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        let table_detail = profile_details
            .tables
            .iter()
            .find(|table| table.name == table_name);
        let is_global = table_detail.is_some_and(|table| table.global);
        // The profile the server stores this table in. For a global table that
        // is not the profile the view was opened through, so it is taken from
        // the server rather than worked out here.
        let owner_profile = table_detail
            .map(|table| table.profile_name.clone())
            .unwrap_or_else(|| profile_name.to_string());
        let link_projections = profile_details
            .tables
            .iter()
            .find(|table| table.name == table_name)
            .into_iter()
            .flat_map(|table| table.columns.iter().map(move |column| (table, column)))
            .filter_map(|(table, column)| {
                let behavior = table.column_behaviors.get(&column.name)?;
                let (link_column, source_column) = behavior.generated_from.split_once('.')?;
                Some((
                    column.name.clone(),
                    link_column.to_string(),
                    source_column.to_string(),
                    column.field_type.clone(),
                ))
            })
            .collect::<Vec<_>>();
        let projection_names = link_projections
            .iter()
            .map(|projection| projection.0.as_str())
            .collect::<std::collections::HashSet<_>>();
        let accounting_account_columns = profile_details
            .tables
            .iter()
            .find(|table| table.name == table_name)
            .into_iter()
            .flat_map(|table| table.columns.iter().map(move |column| (table, column)))
            .filter(|(table, column)| {
                column.field_type.eq_ignore_ascii_case("link(ledger_accounts)")
                    && table
                        .column_behaviors
                        .get(&column.name)
                        .is_some_and(|behavior| behavior.generated_from == "accounting")
            })
            .map(|(_, column)| column.name.as_str())
            .collect::<std::collections::HashSet<_>>();
        let current_column_types = table_column_types
            .get(table_name)
            .cloned()
            .unwrap_or_default();

        let table_scripts: Vec<FormTableScript> = grpc_client
            .get_table_scripts(profile_name.to_string(), table_name.to_string())
            .await
            .with_context(|| {
                format!(
                    "Failed to load computed-field scripts for {}.{}",
                    profile_name, table_name
                )
            })
            .map(form_scripts_from_response)?;
        let quantity_ledger_columns = table_structure
            .columns
            .iter()
            .filter(|column| column.quantity_ledger)
            .map(|column| column.name.clone())
            .collect::<std::collections::HashSet<_>>();

        // Create definitions for REGULAR fields first.
        let mut fields: Vec<FieldDefinition> = table_structure
            .columns
            .iter()
            .filter(|col| {
                let logical_type = current_column_types
                    .get(&col.name)
                    .map(String::as_str)
                    .unwrap_or_default();
                !col.is_primary_key
                    && col.name != "deleted"
                    && col.name != "created_at"
                    && col.name != "row_revision"
                    && (!col.read_only || table_name == "ledger_accounts" || col.quantity_ledger)
                    && (!logical_type.to_ascii_lowercase().starts_with("link(")
                        || accounting_account_columns.contains(col.name.as_str()))
                    && !projection_names.contains(col.name.as_str())
            })
            .map(|col| FieldDefinition {
                original_display_name: col.name.clone(),
                display_name: if col.read_only {
                    format!("{} [auto]", col.name)
                } else {
                    col.name.clone()
                },
                data_key: col.name.clone(),
                data_type: col.data_type.clone(),
                is_link: false,
                is_computed: col.read_only,
                link_target_table: None,
            })
            .collect();

        if table_name == "ledger_accounts" {
            fields.retain(|field| {
                !matches!(field.data_key.as_str(), "segment" | "parent_account_id")
            });
            if let Some(currency) = fields
                .iter_mut()
                .find(|field| field.data_key == "denomination_currency")
            {
                currency.is_computed = false;
                currency.original_display_name = "denomination_currency".to_string();
                currency.display_name = "denomination_currency".to_string();
            }
            fields.insert(
                0,
                FieldDefinition {
                    original_display_name: "account".to_string(),
                    display_name: "account".to_string(),
                    data_key: "account".to_string(),
                    data_type: "text".to_string(),
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
            );
        }

        // Append each real link field followed by immutable projections of its
        // target table's additional configured display columns.
        let mut reference_displays = Vec::new();
        let mut projection_fields = std::collections::HashMap::new();
        for col in table_structure
            .columns
            .iter()
            .filter(|col| {
                !accounting_account_columns.contains(col.name.as_str())
                    && current_column_types
                    .get(&col.name)
                    .is_some_and(|field_type| field_type.to_ascii_lowercase().starts_with("link("))
            })
        {
            let field_type = current_column_types.get(&col.name).cloned().unwrap_or_default();
            let normalized_field_type = field_type.to_ascii_lowercase();
            let full_target_table_name = normalized_field_type
                .trim()
                .strip_prefix("link(")
                .and_then(|value| value.strip_suffix(')'))
                .unwrap_or_default()
                .to_string();
            let field_display_name = col.name.clone();
            let target_detail = profile_details
                .tables
                .iter()
                .find(|table| table.name == full_target_table_name);

            let reference_field = fields.len();
            fields.push(FieldDefinition {
                original_display_name: field_display_name.clone(),
                display_name: field_display_name,
                data_key: col.name.clone(),
                data_type: col.data_type.clone(),
                is_link: true,
                is_computed: false,
                link_target_table: Some(full_target_table_name.clone()),
            });

            let mut read_only_fields = Vec::new();
            if let Some(target_detail) = target_detail {
                for (position, display_column) in
                    target_detail.row_display_columns.iter().enumerate().skip(1)
                {
                    let field_index = fields.len();
                    let data_type = target_detail
                        .columns
                        .iter()
                        .find(|column| column.name == *display_column)
                        .map(|column| column.field_type.clone())
                        .unwrap_or_else(|| "text".to_string());
                    let original_display_name =
                        format!("{}.{}", full_target_table_name, display_column);
                    fields.push(FieldDefinition {
                        original_display_name: original_display_name.clone(),
                        display_name: format!("{} [auto]", original_display_name),
                        data_key: format!(
                            "__link_display_{}_{}",
                            col.name, position
                        ),
                        data_type,
                        is_link: false,
                        is_computed: true,
                        link_target_table: None,
                    });
                    read_only_fields.push(field_index);
                }
            }
            reference_displays.push(ReferenceDisplayFields {
                reference_field,
                read_only_fields,
            });

            let mut owned = Vec::new();
            for projection in link_projections
                .iter()
                .filter(|projection| projection.1 == col.name)
            {
                let field_index = fields.len();
                fields.push(FieldDefinition {
                    original_display_name: projection.0.clone(),
                    display_name: format!("{} [linked]", projection.0),
                    data_key: projection.0.clone(),
                    data_type: projection.3.clone(),
                    is_link: false,
                    is_computed: true,
                    link_target_table: None,
                });
                owned.push((field_index, projection.2.clone()));
            }
            if !owned.is_empty() {
                projection_fields.insert(reference_field, owned);
            }
        }

        // Reverse relationships are view-only and stay below all stored fields
        // and forward (parent) relationships.
        let child_references = app_state
            .table_catalog
            .as_ref()
            .filter(|catalog| catalog.scope.profile_name() == profile_name)
            .into_iter()
            .flat_map(|catalog| catalog.tables.iter())
            .flat_map(|candidate| {
                candidate
                    .depends_on
                    .iter()
                    .filter(|dependency| dependency.table_name == table_name)
                    .map(move |dependency| (candidate, dependency))
            })
            .map(|(candidate, dependency)| {
                let field_index = fields.len();
                fields.push(FieldDefinition {
                    original_display_name: candidate.name.clone(),
                    display_name: format!("{} [children]", candidate.name),
                    data_key: format!("__child_reference_{}", candidate.name),
                    data_type: "count".to_string(),
                    is_link: false,
                    is_computed: true,
                    link_target_table: None,
                });
                ChildReferenceField {
                    field_index,
                    child_table: candidate.name.clone(),
                    // The child names the link; that name is its column.
                    foreign_key: dependency.column_name.clone(),
                }
            })
            .collect::<Vec<_>>();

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
        let mut form_state =
            FormState::new(profile_name.to_string(), table_name.to_string(), fields);
        form_state.is_global = is_global;
        form_state.owner_profile = owner_profile;
        form_state.set_reference_displays(reference_displays);
        form_state.set_link_projection_fields(projection_fields);
        form_state.set_child_references(child_references);
        let quantity_ledger_fields = form_state
            .fields
            .iter()
            .enumerate()
            .filter(|(_, field)| quantity_ledger_columns.contains(&field.data_key))
            .map(|(index, _)| index)
            .collect();
        form_state.set_quantity_ledger_fields(quantity_ledger_fields);
        if let Some(current_types) = table_column_types.get(table_name) {
            for field in &mut form_state.fields {
                if let Some(logical_type) = current_types.get(&field.data_key) {
                    field.data_type = logical_type.clone();
                }
            }
        }
        form_state.set_user_preferences(
            app_state.auth_state.timezone.clone(),
            app_state.auth_state.phone_country.clone(),
        );
        form_state.table_column_types = table_column_types;
        form_state.table_column_currencies = table_column_currencies;
        form_state.set_table_scripts(table_scripts);

        #[cfg(feature = "validation")]
        match grpc_client
            .get_table_validation(profile_name.to_string(), table_name.to_string())
            .await
        {
            Ok(response) => {
                let validation_set = build_form_validation_set(&form_state.fields, response.fields);
                form_state.set_validation_rules(validation_set.canvas, validation_set.server);
            }
            Err(error) => {
                tracing::warn!(
                    "Failed to fetch validation rules for {}.{}: {}",
                    profile_name,
                    table_name,
                    error
                );
            }
        }

        Ok(form_state)
    }

    pub async fn initialize_add_logic_table_data(
        grpc_client: &mut GrpcClient,
        add_logic_state: &mut AddLogicState,
        profile_tree: &common::proto::komp_ac::table_definition::ProfileTreeResponse,
    ) -> Result<String> {
        let profile_name_clone_opt = Some(add_logic_state.profile_name.clone());
        let table_name_opt_clone = add_logic_state.selected_table_name.clone();

        let available_table_names: Vec<String> = profile_tree
            .profiles
            .iter()
            .find(|profile| profile.name == add_logic_state.profile_name)
            .map(|profile| {
                profile
                    .tables
                    .iter()
                    .map(|table| table.name.clone())
                    .filter(|table_name| {
                        add_logic_state.selected_table_name.as_deref() != Some(table_name.as_str())
                    })
                    .collect()
            })
            .unwrap_or_default();

        let linked_table_names: Vec<String> = profile_tree
            .profiles
            .iter()
            .find(|profile| profile.name == add_logic_state.profile_name)
            .and_then(|profile| {
                add_logic_state
                    .selected_table_name
                    .as_ref()
                    .and_then(|selected_table| {
                        profile
                            .tables
                            .iter()
                            .find(|table| &table.name == selected_table)
                            .map(|table| {
                                table
                                    .depends_on
                                    .iter()
                                    .map(|dependency| dependency.column_name.clone())
                                    .collect::<Vec<_>>()
                            })
                    })
            })
            .unwrap_or_default();

        let table_relationships = profile_tree
            .profiles
            .iter()
            .find(|profile| profile.name == add_logic_state.profile_name)
            .map(|profile| {
                profile
                    .tables
                    .iter()
                    .map(|table| {
                        let parents = table
                            .depends_on
                            .iter()
                            .map(|dependency| dependency.column_name.clone())
                            .collect::<Vec<_>>();
                        (table.name.clone(), parents)
                    })
                    .collect()
            })
            .unwrap_or_default();

        add_logic_state.set_available_table_names(available_table_names.clone());
        add_logic_state.set_linked_table_names(linked_table_names.clone());
        add_logic_state.set_table_relationships(table_relationships);

        if let (Some(profile_name_clone), Some(table_name_clone)) =
            (profile_name_clone_opt, table_name_opt_clone)
        {
            match grpc_client
                .get_table_structure(profile_name_clone.clone(), table_name_clone.clone())
                .await
            {
                Ok(response) => {
                    let columns_with_types = response
                        .columns
                        .into_iter()
                        .filter(|col| !is_system_column(&col.name))
                        .map(|col| (col.name, col.data_type))
                        .collect::<Vec<_>>();
                    let column_names = columns_with_types
                        .iter()
                        .map(|(name, _)| name.clone())
                        .collect::<Vec<_>>();

                    add_logic_state
                        .set_table_columns_with_types(&table_name_clone, columns_with_types);

                    Ok(format!(
                        "Loaded {} columns for table '{}' and {} available tables.",
                        column_names.len(),
                        table_name_clone,
                        available_table_names.len(),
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
                        "Warning: Could not load table structure for '{}'. Loaded {} available tables for autocomplete.",
                        table_name_clone,
                        available_table_names.len(),
                    ))
                }
            }
        } else {
            Ok(format!(
                "No table selected for Add Logic. Loaded {} available tables for autocomplete.",
                available_table_names.len(),
            ))
        }
    }

    /// Fetches columns for a specific table (used for table.column autocomplete)
    pub async fn fetch_columns_for_table(
        grpc_client: &mut GrpcClient,
        profile_name: &str,
        table_name: &str,
    ) -> Result<Vec<String>> {
        Self::fetch_columns_with_types_for_table(grpc_client, profile_name, table_name)
            .await
            .map(|columns| columns.into_iter().map(|(name, _)| name).collect())
    }

    pub async fn fetch_columns_with_types_for_table(
        grpc_client: &mut GrpcClient,
        profile_name: &str,
        table_name: &str,
    ) -> Result<Vec<(String, String)>> {
        match grpc_client
            .get_table_structure(profile_name.to_string(), table_name.to_string())
            .await
        {
            Ok(response) => {
                let columns = response
                    .columns
                    .into_iter()
                    .filter(|col| !is_system_column(&col.name))
                    .map(|col| (col.name, col.data_type))
                    .collect();
                Ok(columns)
            }
            Err(e) => {
                tracing::warn!(
                    "Failed to fetch columns for {}.{}: {}",
                    profile_name,
                    table_name,
                    e
                );
                Err(e)
            }
        }
    }

    // TODO REFACTOR (maybe)
    pub async fn initialize_app_state(
        grpc_client: &mut GrpcClient,
        app_state: &mut AppState,
    ) -> Result<()> {
        let profile_tree = grpc_client
            .get_profile_tree()
            .await
            .context("Failed to get profile tree")?;

        app_state.profile_tree = profile_tree;
        Ok(())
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

    /// Load the last row by stable id without OFFSET or COUNT(*).
    pub async fn load_last_table_data(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
    ) -> Result<String> {
        let response = grpc_client
            .get_last_table_data(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
            )
            .await
            .context(format!(
                "Failed to load last row for table {}.{}",
                form_state.profile_name, form_state.table_name
            ))?;
        let last_id = u64::try_from(response.last_id).with_context(|| {
            format!(
                "GetLastTableData returned negative id {} for {}.{}",
                response.last_id, form_state.profile_name, form_state.table_name
            )
        })?;
        // Unfiltered forms use these legacy navigation slots as stable id
        // bounds. Filtered forms continue to use ordinal positions/counts.
        form_state.total_count = last_id;
        form_state.current_position = last_id.max(1);

        match response.row {
            Some(row) if last_id > 0 => {
                form_state
                    .update_from_response(LoadedFormRecord::from_table_response(row, last_id))
                    .map_err(anyhow::Error::msg)?;
                crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
                Self::refresh_child_reference_counts(grpc_client, form_state).await?;
            }
            None if last_id == 0 => {
                form_state.begin_new_row();
                Self::refresh_child_reference_counts(grpc_client, form_state).await?;
            }
            Some(_) => bail!(
                "GetLastTableData returned a row with zero last id for {}.{}",
                form_state.profile_name,
                form_state.table_name
            ),
            None => bail!(
                "GetLastTableData returned last id {} without a row for {}.{}",
                last_id,
                form_state.profile_name,
                form_state.table_name
            ),
        }

        Ok(format!(
            "Loaded record #{} for table {}.{}",
            form_state.id,
            form_state.profile_name,
            form_state.table_name
        ))
    }

    /// Navigate an unfiltered form by stable row id. Deleted rows and gaps in
    /// BIGSERIAL values are skipped by the server's keyset query.
    pub async fn load_adjacent_table_data(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
        delta: i32,
    ) -> Result<String> {
        use common::proto::komp_ac::tables_data::RowIdDirection;

        let direction = if delta < 0 {
            RowIdDirection::Previous
        } else {
            RowIdDirection::Next
        };
        let anchor_id = if form_state.id > 0 {
            form_state.id
        } else if delta < 0 {
            i64::try_from(form_state.total_count)
                .context("Last form row id exceeds the supported range")?
                .saturating_add(1)
        } else {
            0
        };
        let response = grpc_client
            .get_adjacent_table_data(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                anchor_id,
                direction,
            )
            .await?;

        match response.row {
            Some(row) => {
                form_state
                    .update_from_response(LoadedFormRecord::from_table_response(row, 0))
                    .map_err(anyhow::Error::msg)?;
                form_state.current_position = u64::try_from(form_state.id)
                    .context("Server returned a negative row id")?;
                form_state.total_count = form_state.total_count.max(form_state.current_position);
                crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
                Self::refresh_child_reference_counts(grpc_client, form_state).await?;
                Ok(format!(
                    "Loaded record #{} for table {}.{}",
                    form_state.id, form_state.profile_name, form_state.table_name
                ))
            }
            None if delta > 0 => {
                form_state.begin_new_row();
                Ok(format!(
                    "New entry mode for table {}.{}",
                    form_state.profile_name, form_state.table_name
                ))
            }
            None => {
                form_state.current_position = if form_state.id > 0 {
                    u64::try_from(form_state.id)
                        .context("Current row id exceeds the supported range")?
                } else {
                    form_state.total_count.saturating_add(1).max(1)
                };
                Ok("Already at the first record".to_string())
            }
        }
    }

    pub async fn refresh_child_reference_counts(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
    ) -> Result<()> {
        let references = form_state
            .child_references
            .values()
            .cloned()
            .collect::<Vec<_>>();
        for reference in references {
            let count = if form_state.id <= 0 {
                0
            } else {
                grpc_client
                    .count_table_rows(
                        form_state.profile_name.clone(),
                        reference.child_table.clone(),
                        reference.foreign_key.clone(),
                        form_state.id.to_string(),
                    )
                    .await
                    .with_context(|| {
                        format!(
                            "Failed to count {} rows referencing {}.{}",
                            reference.child_table, form_state.table_name, form_state.id
                        )
                    })?
            };
            form_state.set_child_reference_count(reference.field_index, count);
        }
        Ok(())
    }

    pub async fn apply_form_filter(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
        filter: FormFilter,
        initial_position: FormFilterInitialPosition,
    ) -> Result<()> {
        if !filter.restricts_rows() {
            bail!("A form filter must contain search text or a column constraint");
        }
        for data_key in filter.locked_values.keys() {
            if !form_state.fields.iter().any(|field| &field.data_key == data_key) {
                bail!(
                    "Filter value targets missing field '{}.{}'",
                    form_state.table_name,
                    data_key
                );
            }
        }

        let total_count = grpc_client
            .count_search_rows(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                filter.free_query.clone(),
                filter.constraints.clone(),
            )
            .await
            .context("Failed to count filtered form rows")?;
        form_state.active_filter = Some(filter);
        form_state.total_count = total_count;
        form_state.current_position = match initial_position {
            FormFilterInitialPosition::Selected { offset, .. } if total_count > 0 => {
                offset.saturating_add(1).min(total_count)
            }
            FormFilterInitialPosition::Selected { .. } => 1,
            FormFilterInitialPosition::NewEntry if total_count > 0 => total_count + 1,
            FormFilterInitialPosition::NewEntry => 1,
        };
        if let FormFilterInitialPosition::Selected { record_id, .. } = initial_position
            && total_count > 0
        {
            let response = grpc_client
                .get_table_data(
                    form_state.profile_name.clone(),
                    form_state.table_name.clone(),
                    record_id,
                )
                .await
                .context("Failed to load selected filtered form row")?;
            let position = form_state.current_position;
            form_state.update_from_response(LoadedFormRecord::from_table_response(response, position))
            .map_err(anyhow::Error::msg)?;
            crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
            Self::refresh_child_reference_counts(grpc_client, form_state).await?;
        } else {
            Self::load_table_data_by_position(grpc_client, form_state).await?;
        }
        Ok(())
    }

    pub async fn refresh_form_count(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
    ) -> Result<u64> {
        let count = if let Some(filter) = &form_state.active_filter {
            grpc_client
                .count_search_rows(
                    form_state.profile_name.clone(),
                    form_state.table_name.clone(),
                    filter.free_query.clone(),
                    filter.constraints.clone(),
                )
                .await
                .context("Failed to refresh filtered form count")?
        } else {
            grpc_client
                .get_table_data_count(
                    form_state.profile_name.clone(),
                    form_state.table_name.clone(),
                )
                .await
                .context("Failed to refresh form count")?
        };
        form_state.total_count = count;
        Ok(count)
    }

    async fn load_filtered_table_data_by_position(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
        filter: &FormFilter,
    ) -> Result<String> {
        if form_state.current_position == 0
            || form_state.current_position > form_state.total_count
            || form_state.total_count == 0
        {
            form_state.begin_new_row();
            return Ok(format!(
                "New filtered entry for table {}.{}",
                form_state.profile_name, form_state.table_name
            ));
        }

        let offset = u32::try_from(form_state.current_position - 1)
            .context("Filtered form position exceeds the supported search offset")?;
        let response = grpc_client
            .search(
                form_state.profile_name.clone(),
                Some(form_state.table_name.clone()),
                filter.free_query.clone(),
                filter.constraints.clone(),
                Some(1),
                Some(offset),
                filter.order.clone(),
            )
            .await
            .context("Failed to load filtered form row")?;
        let hit = response
            .hits
            .into_iter()
            .next()
            .context("Filtered form position no longer exists")?;
        let response = grpc_client
            .get_table_data(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                hit.id,
            )
            .await
            .context("Failed to load filtered form row data")?;
        let position = form_state.current_position;
        form_state.update_from_response(LoadedFormRecord::from_table_response(response, position))
        .map_err(anyhow::Error::msg)?;
        crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
        Self::refresh_child_reference_counts(grpc_client, form_state).await?;
        Ok(format!(
            "Loaded filtered entry {}/{} for table {}.{}",
            form_state.current_position,
            form_state.total_count,
            form_state.profile_name,
            form_state.table_name
        ))
    }

    pub async fn load_table_data_by_position(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
    ) -> Result<String> {
        if let Some(filter) = form_state.active_filter.clone() {
            return Self::load_filtered_table_data_by_position(grpc_client, form_state, &filter)
                .await;
        }
        if form_state.current_position == 0
            || (form_state.total_count > 0 && form_state.current_position > form_state.total_count)
        {
            form_state.begin_new_row();
            return Ok(format!(
                "New entry mode for table {}.{}",
                form_state.profile_name, form_state.table_name
            ));
        }
        if form_state.total_count == 0 && form_state.current_position == 1 {
            form_state.begin_new_row();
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
                form_state.update_from_response(LoadedFormRecord::from_table_response(
                    response,
                    form_state.current_position,
                ))
                .map_err(anyhow::Error::msg)?;
                crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
                Self::refresh_child_reference_counts(grpc_client, form_state).await?;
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

    pub async fn load_table_data_by_record_id(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
        record_id: i64,
    ) -> Result<String> {
        let profile_name = form_state.profile_name.clone();
        let table_name = form_state.table_name.clone();
        if form_state.active_filter.is_none() {
            let response = grpc_client
                .get_table_data(profile_name.clone(), table_name.clone(), record_id)
                .await
                .context("Failed to load form row by id")?;
            let row_id = u64::try_from(record_id).context("Record id cannot be negative")?;
            form_state
                .update_from_response(LoadedFormRecord::from_table_response(response, row_id))
                .map_err(anyhow::Error::msg)?;
            form_state.total_count = form_state.total_count.max(row_id);
            crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
            Self::refresh_child_reference_counts(grpc_client, form_state).await?;
            return Ok(format!(
                "Loaded record #{} for table {}.{}",
                record_id, profile_name, table_name
            ));
        }
        let total_count = grpc_client
            .get_table_data_count(profile_name.clone(), table_name.clone())
            .await
            .with_context(|| {
                format!(
                    "Failed to get count for table {}.{}",
                    profile_name, table_name
                )
            })?;

        if total_count == 0 {
            bail!(
                "Record {} was not found in empty table {}.{}",
                record_id,
                profile_name,
                table_name
            );
        }

        let mut low = 1u64;
        let mut high = total_count;
        while low <= high {
            let position = low + (high - low) / 2;
            let response = grpc_client
                .get_table_data_by_position(
                    profile_name.clone(),
                    table_name.clone(),
                    position as i32,
                )
                .await
                .with_context(|| {
                    format!(
                        "Failed to load position {} for table {}.{}",
                        position, profile_name, table_name
                    )
                })?;

            let row_id = response
                .data
                .get("id")
                .and_then(|id| id.parse::<i64>().ok())
                .with_context(|| {
                    format!(
                        "Loaded position {} for table {}.{} did not include a valid id",
                        position, profile_name, table_name
                    )
                })?;

            if row_id == record_id {
                form_state.total_count = total_count;
                form_state.update_from_response(LoadedFormRecord::from_table_response(response, position))
                .map_err(anyhow::Error::msg)?;
                crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
                Self::refresh_child_reference_counts(grpc_client, form_state).await?;
                return Ok(format!(
                    "Loaded entry {}/{} for table {}.{}",
                    form_state.current_position,
                    form_state.total_count,
                    form_state.profile_name,
                    form_state.table_name
                ));
            }

            if row_id < record_id {
                low = position + 1;
            } else if position == 1 {
                break;
            } else {
                high = position - 1;
            }
        }

        bail!(
            "Record {} was not found in table {}.{}",
            record_id,
            profile_name,
            table_name
        )
    }

    pub async fn handle_save_outcome(
        save_outcome: SaveOutcome,
        _grpc_client: &mut GrpcClient,
        _app_state: &mut AppState,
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

    /// Reload validation rules for an already-open form editor.
    pub async fn apply_table_validation_for_form(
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

        if let Some(editor) = app_state.editor_for_path(path) {
            #[cfg(feature = "validation")]
            {
                let validation_set =
                    build_form_validation_set(&editor.data_provider().fields, resp.fields);
                let has_any_validation = validation_set.canvas.iter().any(Option::is_some);

                editor
                    .data_provider_mut()
                    .set_validation_rules(validation_set.canvas.clone(), validation_set.server);

                for (field_index, config) in validation_set.canvas.into_iter().enumerate() {
                    if let Some(config) = config {
                        editor.set_field_validation(field_index, config);
                    } else {
                        editor.remove_field_validation(field_index);
                    }
                }

                editor.set_validation_enabled(has_any_validation);
            }
        }

        Ok(())
    }
}
