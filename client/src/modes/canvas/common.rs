// src/modes/canvas/common.rs

use crate::tui::terminal::core::TerminalCore;
use crate::state::pages::form::FormState;
use crate::state::state::AppState;
use crate::services::grpc_client::GrpcClient;
use crate::tui::functions::common::form::{save, revert};

/// Main handler for common core actions
pub async fn handle_core_action(
    action: &str,
    form_state: &mut FormState,
    grpc_client: &mut GrpcClient,
    terminal: &mut TerminalCore,
    app_state: &mut AppState,
    current_position: &mut u64,
    total_count: u64,
) -> Result<(bool, String), Box<dyn std::error::Error>> {
    match action {
        "save" => {
            let message = save(
                form_state,
                grpc_client,
                &mut app_state.ui.is_saved,
                current_position,
                total_count,
            ).await?;
            Ok((false, message))
        },
        "force_quit" => {
            terminal.cleanup()?;
            Ok((true, "Force exiting without saving.".to_string()))
        },
        "save_and_quit" => {
            let message = save(
                form_state,
                grpc_client,
                &mut app_state.ui.is_saved,
                current_position,
                total_count,
            ).await?;
            terminal.cleanup()?;
            Ok((true, format!("{}. Exiting application.", message)))
        },
        "revert" => {
            let message = revert(
                form_state,
                grpc_client,
                current_position,
                total_count,
            ).await?;
            Ok((false, message))
        },
        _ => Ok((false, format!("Core action not handled: {}", action))),
    }
}
