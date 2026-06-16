use anyhow::Result;
use tracing::{error, info, warn};

use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

pub async fn process_pending_export_preview_fetch(
    app_state: &mut AppState,
    router: &mut Router,
    grpc_client: &mut GrpcClient,
    command_message: &mut String,
) -> Result<bool> {
    let mut needs_redraw = false;

    if let Some((profile_name, table_name)) = app_state.pending_export_preview_fetch.take() {
        if let Page::Export(page) = &mut router.current {
            if page.state.target_profile == profile_name && page.state.target_table == table_name {
                info!(
                    "Fetching export preview for {}.{}",
                    profile_name, table_name
                );

                let fetch_message =
                    match crate::pages::import_export::export::logic::load_export_preview(
                        &mut page.state,
                        grpc_client,
                    )
                    .await
                    {
                        Ok(message) => message,
                        Err(error) => {
                            error!(
                                "Error fetching export preview for {}.{}: {}",
                                profile_name, table_name, error
                            );
                            format!("Error fetching export preview: {}", error)
                        }
                    };

                *command_message = fetch_message;
                page.sync_editor_from_state();
                needs_redraw = true;
            } else {
                error!(
                    "Mismatch in pending_export_preview_fetch: app_state wants {}.{}, \
                     but Export view is for {}.{}",
                    profile_name, table_name, page.state.target_profile, page.state.target_table
                );
            }
        } else {
            warn!(
                "Pending export preview fetch for {}.{} but Export view is not active. Ignored.",
                profile_name, table_name
            );
        }
    }

    Ok(needs_redraw)
}
