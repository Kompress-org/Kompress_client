use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use anyhow::Result;
use tracing::{error, info, warn};

use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use common::proto::kompress::table_validation::TableValidationResponse;

async fn fetch_table_context(
    grpc_client: &mut GrpcClient,
    profile_name: &str,
    table_name: &str,
) -> Result<(TableValidationResponse, Vec<(String, common::field_type::FieldType)>)> {
    let validation_response = grpc_client
        .get_table_validation(profile_name.to_string(), table_name.to_string())
        .await?;
    let details = grpc_client
        .get_profile_details(profile_name.to_string())
        .await
        .and_then(crate::table_scope::validate_profile_details)?;
    let table = details
        .tables
        .into_iter()
        .find(|table| table.name == table_name)
        .ok_or_else(|| {
            anyhow::anyhow!("Table '{}' was not found in profile details", table_name)
        })?;
    let column_behaviors = table.column_behaviors;
    let columns = table
        .columns
        .into_iter()
        .filter(|column| {
            !column_behaviors
                .get(&column.name)
                .is_some_and(|behavior| behavior.read_only)
        })
        .map(|column| {
            common::field_type::FieldType::parse(&column.field_type)
                .map(|kind| (column.name, kind))
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok((validation_response, columns))
}

async fn fetch_assignment_options(
    grpc_client: &mut GrpcClient,
    profile_name: &str,
) -> Result<(
    Vec<common::proto::kompress::table_validation::ValidationRuleDefinition>,
    Vec<common::proto::kompress::table_validation::ValidationSetDefinition>,
)> {
    let rules = grpc_client
        .list_validation_rules(profile_name.to_string())
        .await?
        .rules;
    let sets = grpc_client
        .list_validation_sets(profile_name.to_string())
        .await?
        .sets;
    Ok((rules, sets))
}

fn loaded_context_message(
    column_count: usize,
    validation_count: usize,
    target_column: &str,
    load_warning: Option<String>,
) -> String {
    if column_count == 0 {
        crate::tr!("validation-no-columns-table")
    } else if validation_count == 0 {
        crate::tr!("validation-loaded-no-validations", "columns" => column_count as i64)
    } else if load_warning.is_some() {
        crate::tr!(
            "validation-loaded-simplified",
            "columns" => column_count as i64,
            "validations" => validation_count as i64,
            "column" => target_column.to_string()
        )
    } else {
        crate::tr!(
            "validation-loaded",
            "columns" => column_count as i64,
            "validations" => validation_count as i64
        )
    }
}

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
            {
                info!(
                    "Fetching add validation table context for {}.{}",
                    profile_name, table_name
                );

                let fetch_message =
                    match fetch_table_context(grpc_client, &profile_name, &table_name).await {
                        Ok((response, columns)) => {
                            let validation_count = response.fields.len();
                            let load_warning =
                                page.set_table_context_with_types(columns, response.fields);
                            loaded_context_message(
                                page.state.table_columns.len(),
                                validation_count,
                                &page.state.target_column,
                                load_warning,
                            )
                        }
                        Err(e) => {
                            error!(
                                "Error fetching validation page context for {}.{}: {}",
                                profile_name, table_name, e
                            );
                            format!("Error fetching validation page context: {}", e)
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

pub async fn refresh_active_validation_page_context(
    router: &mut Router,
    orchestrator: &mut ClientFocusManager,
    grpc_client: &mut GrpcClient,
    command_message: &mut String,
) -> Result<bool> {
    let Page::AddValidation(page) = &mut router.current else {
        return Ok(false);
    };

    let profile_name = page.state.profile_name.clone();
    let Some(table_name) = page.state.selected_table_name.clone() else {
        return Ok(false);
    };

    let mut needs_redraw = false;

    if page.needs_table_context_fetch() {
        info!(
            "Refreshing add validation table context for {}.{}",
            profile_name, table_name
        );

        match fetch_table_context(grpc_client, &profile_name, &table_name).await {
            Ok((response, columns)) => {
                let validation_count = response.fields.len();
                let load_warning = page.set_table_context_with_types(columns, response.fields);
                let message = loaded_context_message(
                    page.state.table_columns.len(),
                    validation_count,
                    &page.state.target_column,
                    load_warning,
                );
                info!("{}", message);
                orchestrator.apply_client_focus_intent(crate::focus_manager::register_page(
                    page.page_spec(),
                ));
                needs_redraw = true;
            }
            Err(error) => {
                error!(
                    "Error refreshing validation page context for {}.{}: {}",
                    profile_name, table_name, error
                );
                *command_message = format!("Error fetching validation page context: {}", error);
                needs_redraw = true;
            }
        }
    }

    if page.state.needs_assignment_options_fetch() {
        info!(
            "Refreshing validation assignment options for {}",
            profile_name
        );

        match fetch_assignment_options(grpc_client, &profile_name).await {
            Ok((rules, sets)) => {
                page.state.set_assignment_options(rules, sets);
                page.set_assignment_options_loaded();
                orchestrator.apply_client_focus_intent(crate::focus_manager::register_page(
                    page.page_spec(),
                ));
                needs_redraw = true;
            }
            Err(error) => {
                error!(
                    "Error refreshing validation assignment options for {}: {}",
                    profile_name, error
                );
                *command_message =
                    format!("Error fetching validation assignment options: {}", error);
                needs_redraw = true;
            }
        }
    }

    Ok(needs_redraw)
}
