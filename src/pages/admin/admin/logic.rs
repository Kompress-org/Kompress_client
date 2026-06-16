use crate::focus_manager::FocusIntent;
use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

pub fn handle_open_admin_picker(
    state: &mut AppState,
    orchestrator: &mut InputOrchestrator<'_>,
    grpc: &mut GrpcClient,
    router: &mut Router,
) {
    let Page::Admin(admin_state) = &mut router.current else {
        return;
    };

    let picker_result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(
            crate::pages::admin::admin::loader::build_admin_picker_with_server_data(
                grpc,
                state,
                admin_state,
            ),
        )
    });

    match picker_result {
        Ok(picker) => orchestrator.apply_focus_intent(FocusIntent::ShowPicker(picker)),
        Err(error) => {
            tracing::error!("Failed to prepare admin picker data: {}", error);
            state.interaction.command_message = format!("Failed to prepare picker data: {}", error);
        }
    }
}
