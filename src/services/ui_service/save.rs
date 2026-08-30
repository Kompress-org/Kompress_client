impl UiService {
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
