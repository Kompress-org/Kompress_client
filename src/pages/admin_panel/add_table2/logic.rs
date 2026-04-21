use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::focus_manager::FocusIntent;
use crate::pages::admin_panel::add_table2::data::AddTableState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{anyhow, Result};
use common::proto::komp_ac::table_definition::{
    ColumnDefinition as ProtoColumnDefinition, PostTableDefinitionRequest,
    TableLink as ProtoTableLink,
};

async fn handle_save_table_action(
    grpc_client: &mut GrpcClient,
    add_table_state: &AddTableState,
) -> Result<String> {
    if add_table_state.table_name.is_empty() {
        return Err(anyhow!("Table name cannot be empty."));
    }
    if add_table_state.columns.is_empty() {
        return Err(anyhow!("Table must have at least one column."));
    }

    let columns = add_table_state
        .columns
        .iter()
        .map(|column| ProtoColumnDefinition {
            name: column.name.clone(),
            field_type: column.data_type.clone(),
        })
        .collect();

    let indexes = add_table_state
        .indexes
        .iter()
        .filter(|index| index.selected)
        .map(|index| index.name.clone())
        .collect();

    let links = add_table_state
        .links
        .iter()
        .filter(|link| link.selected)
        .map(|link| ProtoTableLink {
            linked_table_name: link.linked_table_name.clone(),
            required: false,
        })
        .collect();

    let request = PostTableDefinitionRequest {
        table_name: add_table_state.table_name.clone(),
        columns,
        indexes,
        links,
        profile_name: add_table_state.profile_name.clone(),
    };

    let response = grpc_client.post_table_definition(request).await?;
    if response.success {
        Ok(format!(
            "Table '{}' saved successfully.",
            add_table_state.table_name
        ))
    } else if !response.sql.is_empty() {
        Err(anyhow!("Server failed to save table: {}", response.sql))
    } else {
        Err(anyhow!("Server failed to save table (unknown reason)."))
    }
}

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
