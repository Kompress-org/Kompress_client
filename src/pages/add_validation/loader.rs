use anyhow::Result;
use tracing::{error, info, warn};

use crate::navigation::{Page, Router};
use crate::pages::add_validation::logic::format_field_validation_json;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

pub async fn process_pending_validation_fetch(
    app_state: &mut AppState,
    router: &mut Router,
    grpc_client: &mut GrpcClient,
    command_message: &mut String,
) -> Result<bool> {
    let mut needs_redraw = false;

    if let Some((profile_name, table_name, target_column)) =
        app_state.pending_validation_fetch.take()
    {
        if let Page::AddValidation(page) = &mut router.current {
            if page.state.profile_name == profile_name
                && page.state.selected_table_name.as_deref() == Some(table_name.as_str())
                && page.state.target_column == target_column
            {
                info!(
                    "Fetching add validation rules for {}.{}:{}",
                    profile_name, table_name, target_column
                );

                let fetch_message = match grpc_client
                    .get_table_validation(profile_name.clone(), table_name.clone())
                    .await
                {
                    Ok(response) => {
                        let existing = response
                            .fields
                            .into_iter()
                            .find(|validation| validation.data_key == target_column);

                        let validation_content = match existing.as_ref() {
                            Some(validation) => match format_field_validation_json(validation) {
                                Ok(content) => content,
                                Err(e) => {
                                    error!(
                                        "Failed to format validation JSON for {}.{}:{}: {}",
                                        profile_name, table_name, target_column, e
                                    );
                                    String::new()
                                }
                            },
                            None => String::new(),
                        };

                        page.set_loaded_validation_content(validation_content);

                        if existing.is_some() {
                            format!("Loaded validation for column '{}'.", target_column)
                        } else {
                            format!(
                                "No stored validation for column '{}'. Start editing a new one.",
                                target_column
                            )
                        }
                    }
                    Err(e) => {
                        error!(
                            "Error fetching validation rules for {}.{}:{}: {}",
                            profile_name, table_name, target_column, e
                        );
                        format!("Error fetching validation rules: {}", e)
                    }
                };

                if !fetch_message.contains("Error") {
                    info!("{}", fetch_message);
                } else {
                    *command_message = fetch_message;
                }

                needs_redraw = true;
            } else {
                error!(
                    "Mismatch in pending_validation_fetch: app_state wants {}.{}:{}, \
                     but AddValidation view is for {}.{:?}:{}",
                    profile_name,
                    table_name,
                    target_column,
                    page.state.profile_name,
                    page.state.selected_table_name,
                    page.state.target_column
                );
            }
        } else {
            warn!(
                "Pending validation fetch for {}.{}:{} but AddValidation view is not active. Ignored.",
                profile_name, table_name, target_column
            );
        }
    }

    Ok(needs_redraw)
}
