use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::focus_manager::FocusIntent;
use crate::pages::add_validation::logic::build_field_validation;
use crate::pages::add_validation_set::data::AddValidationSetState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{anyhow, Result};
use common::proto::komp_ac::table_validation::{
    UpsertValidationRuleRequest, ValidationRuleDefinition,
};

#[derive(Debug, Clone)]
pub struct SaveValidationRuleDraft {
    pub profile_name: String,
    pub name: String,
    pub description: Option<String>,
    pub validation: common::proto::komp_ac::table_validation::FieldValidation,
}

impl TryFrom<&AddValidationSetState> for SaveValidationRuleDraft {
    type Error = anyhow::Error;

    fn try_from(value: &AddValidationSetState) -> Result<Self> {
        let name = value.rule_name_input.trim();
        if name.is_empty() {
            return Err(anyhow!("Rule name cannot be empty."));
        }

        let description = value.description_input.trim();
        let mut validation_state = value.validation.clone();
        validation_state.target_column = "ignored".to_string();

        Ok(Self {
            profile_name: value.profile_name.clone(),
            name: name.to_string(),
            description: (!description.is_empty()).then(|| description.to_string()),
            validation: build_field_validation(&validation_state)?,
        })
    }
}

pub fn format_rule_preview_text(state: &AddValidationSetState) -> String {
    let mut lines = vec![
        format!("Profile: {}", state.profile_name),
        format!("Rule name: {}", state.rule_name_input.trim()),
    ];

    if !state.description_input.trim().is_empty() {
        lines.push(format!("Description: {}", state.description_input.trim()));
    }

    match SaveValidationRuleDraft::try_from(state) {
        Ok(draft) => {
            lines.push(String::new());
            lines.push("UpsertValidationRule payload".to_string());
            let definition = ValidationRuleDefinition {
                name: draft.name,
                description: draft.description,
                validation: Some(draft.validation),
            };
            match serde_json::to_string_pretty(&definition) {
                Ok(json) => lines.push(json),
                Err(error) => lines.push(format!("Failed to render JSON preview: {}", error)),
            }
        }
        Err(error) => {
            lines.push(String::new());
            lines.push(format!("Preview unavailable: {}", error));
        }
    }

    lines.join("\n")
}

pub async fn handle_save_validation_rule_action(
    grpc_client: &mut GrpcClient,
    draft: SaveValidationRuleDraft,
) -> Result<String> {
    let request = UpsertValidationRuleRequest {
        profile_name: draft.profile_name,
        rule: Some(ValidationRuleDefinition {
            name: draft.name.clone(),
            description: draft.description,
            validation: Some(draft.validation),
        }),
    };

    let response = grpc_client.upsert_validation_rule(request).await?;
    if response.success {
        if response.message.trim().is_empty() {
            Ok(format!("Validation rule '{}' saved.", draft.name))
        } else {
            Ok(response.message)
        }
    } else {
        Err(anyhow!(response.message))
    }
}

pub fn handle_save_side_effect(
    draft: AddValidationSetState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut InputOrchestrator,
) {
    orchestrator.apply_focus_intent(FocusIntent::ShowLoading {
        title: "Saving".to_string(),
        message: "Please wait...".to_string(),
    });

    let save_draft = match SaveValidationRuleDraft::try_from(&draft) {
        Ok(draft) => draft,
        Err(error) => {
            state.interaction.command_message = format!("Save failed: {}", error);
            return;
        }
    };

    let sender = state.interaction.save_validation_result_sender.clone();
    let mut grpc_client = grpc.clone();

    tokio::spawn(async move {
        let result = handle_save_validation_rule_action(&mut grpc_client, save_draft).await;
        let _ = sender.send(result).await;
    });
}
