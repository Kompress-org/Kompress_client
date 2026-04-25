use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::focus_manager::FocusIntent;
use crate::pages::admin_panel::add_logic::data::AddLogicState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::steel::expand_script_reference_shorthand;
use anyhow::{anyhow, Result};
use common::proto::komp_ac::table_script::PostTableScriptRequest;

#[derive(Debug, Clone)]
pub struct SaveLogicDraft {
    pub table_definition_id: i64,
    pub logic_name: String,
    pub target_column: String,
    pub script: String,
    pub description: String,
}

impl TryFrom<&AddLogicState> for SaveLogicDraft {
    type Error = anyhow::Error;

    fn try_from(value: &AddLogicState) -> Result<Self> {
        let table_definition_id = value
            .selected_table_id
            .ok_or_else(|| anyhow!("No target table selected."))?;
        let current_table = value
            .selected_table_name
            .as_deref()
            .ok_or_else(|| anyhow!("No target table name selected."))?;

        Ok(Self {
            table_definition_id,
            logic_name: value.logic_name_input.trim().to_string(),
            target_column: value.target_column_input.trim().to_string(),
            script: expand_script_reference_shorthand(&value.script_content, current_table),
            description: value.description_input.trim().to_string(),
        })
    }
}

pub async fn handle_save_logic_action(
    grpc_client: &mut GrpcClient,
    draft: SaveLogicDraft,
) -> Result<String> {
    let table_definition_id = draft.table_definition_id;

    let request = PostTableScriptRequest {
        table_definition_id,
        target_column: draft.target_column.clone(),
        script: draft.script,
        description: draft.description,
    };

    let response = grpc_client.post_table_script(request).await?;

    let mut message = format!("Logic '{}' saved successfully.", draft.logic_name);
    if !response.warnings.trim().is_empty() {
        message.push_str(&format!(" Warnings: {}", response.warnings.trim()));
    }

    Ok(message)
}

pub fn handle_save_side_effect(
    draft: AddLogicState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut InputOrchestrator,
) {
    orchestrator.apply_focus_intent(FocusIntent::ShowLoading {
        title: "Saving".to_string(),
        message: "Please wait...".to_string(),
    });

    let Ok(save_draft) = SaveLogicDraft::try_from(&draft) else {
        state.interaction.command_message = "Save failed: No target table selected.".to_string();
        return;
    };

    let sender = state.interaction.save_logic_result_sender.clone();
    let mut grpc_client = grpc.clone();

    tokio::spawn(async move {
        let result = handle_save_logic_action(&mut grpc_client, save_draft).await;
        let _ = sender.send(result).await;
    });
}
