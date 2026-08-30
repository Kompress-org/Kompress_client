impl UiService {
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
}
