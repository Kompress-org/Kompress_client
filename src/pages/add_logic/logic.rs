use common::blueprint::ScriptEnforcement;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::pages::add_logic::data::AddLogicState;
use crate::pages::add_logic::state::AddLogicPageState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::steel::expand_script_reference_shorthand;
use anyhow::{Result, anyhow};
use common::proto::kompress::table_script::PostTableScriptRequest;
use tui_pages::canvas::{BoundaryExit, CanvasDispatchOutcome};

#[derive(Debug, Clone)]
pub struct SaveLogicDraft {
    pub table_definition_id: i64,
    pub logic_name: String,
    pub target_column: String,
    pub script: String,
    pub enforcement: ScriptEnforcement,
    pub description: String,
    /// Empty lets the server suggest one when it saves the script.
    pub display_equation: String,
}

pub fn focus_intent_from_canvas_dispatch(
    page: &mut AddLogicPageState,
    current_focus: Option<&FocusTarget>,
    outcome: CanvasDispatchOutcome,
) -> Option<FocusIntent> {
    if page.is_script_editor_focus(current_focus) {
        return default_focus_intent_from_canvas_dispatch(outcome);
    }

    match outcome {
        CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasForward) => {
            Some(page.handle_editor_boundary(BoundaryExit::Bottom))
        }
        CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasBackward) => {
            Some(page.handle_editor_boundary(BoundaryExit::Top))
        }
        outcome => default_focus_intent_from_canvas_dispatch(outcome),
    }
}

pub fn default_focus_intent_from_canvas_dispatch(
    outcome: CanvasDispatchOutcome,
) -> Option<FocusIntent> {
    match outcome {
        CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasForward) => {
            tracing::info!("Canvas boundary hit: bottom (Next)");
            Some(FocusIntent::ExitCanvasForward)
        }
        CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasBackward) => {
            tracing::info!("Canvas boundary hit: top (Prev)");
            Some(FocusIntent::ExitCanvasBackward)
        }
        CanvasDispatchOutcome::Applied(_) | CanvasDispatchOutcome::Focus(_) => None,
    }
}

impl TryFrom<&AddLogicState> for SaveLogicDraft {
    type Error = anyhow::Error;

    fn try_from(value: &AddLogicState) -> Result<Self> {
        let table_definition_id = value
            .selected_table_id
            .ok_or_else(|| anyhow!(crate::tr!("error-no-target-table")))?;
        let current_table = value
            .selected_table_name
            .as_deref()
            .ok_or_else(|| anyhow!(crate::tr!("error-no-target-table-name")))?;

        Ok(Self {
            table_definition_id,
            logic_name: value.logic_name_input.trim().to_string(),
            target_column: value.target_column.trim().to_string(),
            script: expand_script_reference_shorthand(&value.script_content, current_table),
            enforcement: value.enforcement,
            description: value.description_input.trim().to_string(),
            display_equation: value.display_equation_input.trim().to_string(),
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
        display_equation: draft.display_equation,
        enforcement: draft.enforcement.to_proto(),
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
    orchestrator: &mut ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-saving-title"),
        crate::tr!("loading-please-wait"),
    ));

    let Ok(save_draft) = SaveLogicDraft::try_from(&draft) else {
        state.interaction.command_message =
            crate::tr!("status-save-failed", "error" => crate::tr!("error-no-target-table"));
        return;
    };

    let sender = state.interaction.save_logic_result_sender.clone();
    let mut grpc_client = grpc.clone();

    tokio::spawn(async move {
        let result = handle_save_logic_action(&mut grpc_client, save_draft).await;
        let _ = sender.send(result).await;
    });
}
