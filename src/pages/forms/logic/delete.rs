fn delete_form_row(
    state: &mut crate::state::app::state::AppState,
    grpc: &mut crate::services::grpc_client::GrpcClient,
    orchestrator: &mut crate::focus_manager::ClientFocusManager,
    path: &str,
    record_id: i64,
) -> bool {
    let Some((profile_name, table_name, position, expected_revision)) =
        state.form_state_for_path_ref(path).map(|fs| {
            (
                fs.profile_name.clone(),
                fs.table_name.clone(),
                fs.current_position,
                fs.record_revision,
            )
        })
    else {
        state.interaction.command_message = "Current form row is not loaded.".to_string();
        return false;
    };

    let delete_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(async {
            grpc.delete_table_data(
                profile_name.clone(),
                table_name.clone(),
                RecordId::try_from(record_id)?,
                expected_revision.ok_or(InvalidValue::RecordRevision)?,
            )
            .await
        })
    });

    match delete_result {
        Ok(response) if response.success => {
            state.clear_form_draft(path, position, record_id);
        }
        Ok(_) => {
            state.interaction.command_message =
                format!("Entry {} was already deleted or not found.", record_id);
            return false;
        }
        Err(error) => {
            let error = if is_row_stale(&error) {
                let latest = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(grpc.get_table_data(
                        profile_name.clone(),
                        table_name.clone(),
                        record_id,
                    ))
                });
                match (state.form_state_for_path_ref(path), latest) {
                    (Some(form_state), Ok(response)) => {
                        with_latest_row_details(error, form_state, &response)
                    }
                    _ => error,
                }
            } else {
                error
            };
            state.interaction.command_message =
                format!("Failed to delete entry {}: {}", record_id, error);
            if is_row_stale(&error) {
                crate::dialog::functions::show_dialog(
                    orchestrator,
                    &crate::tr!("dialog-row-stale-title"),
                    &format!("{:#}", error),
                    vec![crate::tr!("common-ok")],
                    crate::ui::handlers::context::DialogPurpose::RowStale,
                );
            }
            return false;
        }
    }

    let reload_result = {
        let Some(form_state) = state.form_state_for_path(path) else {
            return true;
        };
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(async {
                if !form_state.uses_ordinal_navigation() {
                    let mut message =
                        crate::services::ui_service::UiService::load_adjacent_table_data(
                            grpc, form_state, 1,
                        )
                        .await?;
                    if form_state.id == 0 && form_state.total_count > 0 {
                        message = crate::services::ui_service::UiService::load_adjacent_table_data(
                            grpc, form_state, -1,
                        )
                        .await?;
                    }
                    return Ok(message);
                }
                if form_state.active_filter.is_none() {
                    if form_state.total_count <= 1 || position >= form_state.total_count {
                        return crate::services::ui_service::UiService::load_last_table_data(
                            grpc, form_state,
                        )
                        .await;
                    }
                    form_state.current_position = position;
                    return crate::services::ui_service::UiService::load_table_data_by_position(
                        grpc, form_state,
                    )
                    .await;
                }
                let total_count =
                    crate::services::ui_service::UiService::refresh_form_count(grpc, form_state)
                        .await?;
                if total_count == 0 {
                    form_state.current_position = 1;
                } else if position > total_count {
                    form_state.current_position = total_count;
                } else {
                    form_state.current_position = position;
                }
                crate::services::ui_service::UiService::load_table_data_by_position(
                    grpc, form_state,
                )
                .await
            })
        })
    };

    match reload_result {
        Ok(message) => {
            crate::pages::forms::cursor::apply_navigation_cursor(state, path);
            state.interaction.command_message = format!("Deleted entry {}. {}", record_id, message);
        }
        Err(error) => {
            state.interaction.command_message = format!(
                "Deleted entry {}, but failed to reload table {}.{}: {}",
                record_id, profile_name, table_name, error
            );
        }
    }
    true
}

fn change_position(state: &mut crate::state::app::state::AppState, path: &str, delta: i32) {
    if let Some(fs) = state.form_state_for_path(path) {
        let before = fs.current_position;
        if fs.active_filter.is_some() && fs.filter_position.is_none() {
            // A row outside the matches enters them at the first (next) or last (previous) match.
            fs.current_position = if delta > 0 { 1 } else { fs.total_count.max(1) };
            fs.filter_position = Some(fs.current_position);
        } else if delta > 0 && fs.current_position <= fs.total_count {
            fs.current_position += 1;
        } else if delta < 0 && fs.current_position > 1 {
            fs.current_position -= 1;
        }
        tracing::info!(
            target: "form_entry_navigation",
            "form position updated: path={} delta={} before={} after={} total_count={}",
            path,
            delta,
            before,
            fs.current_position,
            fs.total_count
        );
    }
}
