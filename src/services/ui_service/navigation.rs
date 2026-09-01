impl UiService {
    /// Load the last row and its mode-specific navigation bounds in one RPC.
    pub async fn load_last_table_data(
        grpc_client: &mut GrpcClient,
        form_state: &mut FormState,
    ) -> Result<String> {
        let response = grpc_client
            .get_last_table_data(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                proto_navigation_mode(form_state),
            )
            .await
            .context(format!(
                "Failed to load last row for table {}.{}",
                form_state.profile_name, form_state.table_name
            ))?;
        apply_navigation(form_state, response.navigation)?;

        match response.row {
            Some(row) if form_state.total_count > 0 => {
                let position = form_state.current_position;
                form_state
                    .update_from_response(LoadedFormRecord::from_table_response(row, position))
                    .map_err(anyhow::Error::msg)?;
                crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
                Self::refresh_child_reference_counts(grpc_client, form_state).await?;
            }
            None if form_state.total_count == 0 => {
                form_state.begin_new_row();
                Self::refresh_child_reference_counts(grpc_client, form_state).await?;
            }
            Some(_) => bail!(
                "GetLastTableData returned a row with zero navigation total for {}.{}",
                form_state.profile_name,
                form_state.table_name
            ),
            None => bail!(
                "GetLastTableData returned navigation total {} without a row for {}.{}",
                form_state.total_count,
                form_state.profile_name,
                form_state.table_name
            ),
        }

        Ok(format!(
            "Loaded record #{} for table {}.{}",
            form_state.id, form_state.profile_name, form_state.table_name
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
        let anchor_position = if delta < 0 {
            form_state.current_position.saturating_add(1)
        } else {
            form_state.current_position.saturating_sub(1)
        };
        let response = grpc_client
            .get_adjacent_table_data(
                form_state.profile_name.clone(),
                form_state.table_name.clone(),
                anchor_id,
                direction,
                proto_navigation_mode(form_state),
                anchor_position,
            )
            .await?;
        apply_navigation(form_state, response.navigation)?;

        match response.row {
            Some(row) => {
                let position = form_state.current_position;
                form_state
                    .update_from_response(LoadedFormRecord::from_table_response(row, position))
                    .map_err(anyhow::Error::msg)?;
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
                form_state.current_position = anchor_position.max(1);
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
            if !form_state
                .fields
                .iter()
                .any(|field| &field.data_key == data_key)
            {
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
            form_state
                .update_from_response(LoadedFormRecord::from_table_response(response, position))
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
        form_state
            .update_from_response(LoadedFormRecord::from_table_response(response, position))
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
                let navigation = response.navigation;
                apply_navigation(form_state, navigation)?;
                let position = form_state.current_position;
                form_state
                    .update_from_response(LoadedFormRecord::from_table_response(
                        response,
                        position,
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
        let response = grpc_client
            .get_table_data_with_navigation(
                profile_name.clone(),
                table_name.clone(),
                record_id,
                proto_navigation_mode(form_state),
            )
            .await
            .context("Failed to load form row by id")?;
        apply_navigation(form_state, response.navigation.clone())?;
        let position = form_state.current_position;
        form_state
            .update_from_response(LoadedFormRecord::from_table_response(response, position))
            .map_err(anyhow::Error::msg)?;
        crate::pages::forms::logic::hydrate_link_display(grpc_client, form_state).await;
        Self::refresh_child_reference_counts(grpc_client, form_state).await?;
        Ok(format!(
            "Loaded entry {}/{} for table {}.{}",
            form_state.current_position,
            form_state.total_count,
            profile_name,
            table_name
        ))
    }

}
