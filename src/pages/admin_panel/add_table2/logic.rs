use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::focus_manager::FocusIntent;
use crate::pages::admin_panel::add_table::loader::handle_save_table_action;
use crate::pages::admin_panel::add_table::state::AddTableState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;

pub fn handle_save_side_effect(
    draft: AddTableState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut InputOrchestrator,
) {
    orchestrator.apply_focus_intent(FocusIntent::ShowLoading {
        title: "Saving".to_string(),
        message: "Please wait...".to_string(),
    });

    let sender = state.interaction.save_table_result_sender.clone();
    let mut grpc_client = grpc.clone();

    tokio::spawn(async move {
        let result = handle_save_table_action(&mut grpc_client, &draft).await;
        let _ = sender.send(result).await;
    });
}
