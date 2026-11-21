impl UiService {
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
    ) -> Result<Vec<(String, common::field_type::FieldType)>> {
        let details = grpc_client.get_profile_details(profile_name.to_string()).await
            .and_then(crate::table_scope::validate_profile_details)?;
        let table = details.tables.into_iter().find(|table| table.name == table_name)
            .ok_or_else(|| anyhow::anyhow!("Missing table '{table_name}'"))?;
        table.columns.into_iter()
            .filter(|column| column.child_reference.is_none() && !is_system_column(&column.name))
            .map(|column| {
                Ok((column.name, common::field_type::FieldType::parse(&column.field_type)?))
            })
            .collect()
    }

    // TODO REFACTOR (maybe)
    pub async fn initialize_app_state(
        grpc_client: &mut GrpcClient,
        app_state: &mut AppState,
    ) -> Result<()> {
        let profile_tree = crate::table_scope::load_profile_tree(grpc_client)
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
}
