use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::focus_manager::FocusIntent;
use crate::pages::add_validation::data::AddValidationState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{anyhow, Context, Result};
use common::proto::komp_ac::table_validation::FieldValidation;

#[derive(Debug, Clone)]
pub struct SaveValidationDraft {
    pub profile_name: String,
    pub table_name: String,
    pub target_column: String,
    pub validation_json: String,
}

impl TryFrom<&AddValidationState> for SaveValidationDraft {
    type Error = anyhow::Error;

    fn try_from(value: &AddValidationState) -> Result<Self> {
        let table_name = value
            .selected_table_name
            .clone()
            .ok_or_else(|| anyhow!("No target table name selected."))?;

        Ok(Self {
            profile_name: value.profile_name.clone(),
            table_name,
            target_column: value.target_column.trim().to_string(),
            validation_json: value.validation_content.clone(),
        })
    }
}

pub fn empty_validation_template(target_column: &str) -> String {
    format!(
        "{{\n  \"data_key\": \"{}\",\n  \"required\": true,\n  \"limits\": {{\n    \"min\": 1,\n    \"max\": 64,\n    \"count_mode\": \"CHARS\"\n  }}\n}}",
        target_column
    )
}

pub fn format_field_validation_json(validation: &FieldValidation) -> Result<String> {
    serde_json::to_string_pretty(validation)
        .context("Failed to serialize field validation to JSON")
}

pub fn parse_field_validation_json(content: &str, target_column: &str) -> Result<FieldValidation> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("Validation JSON is empty."));
    }

    let mut validation: FieldValidation =
        serde_json::from_str(trimmed).context("Validation JSON is not valid FieldValidation JSON")?;
    validation.data_key = target_column.to_string();

    Ok(validation)
}

pub async fn handle_save_validation_action(
    grpc_client: &mut GrpcClient,
    draft: SaveValidationDraft,
) -> Result<String> {
    let validation = parse_field_validation_json(&draft.validation_json, &draft.target_column)?;
    let response = grpc_client
        .update_field_validation(
            draft.profile_name,
            draft.table_name,
            draft.target_column.clone(),
            validation,
        )
        .await?;

    if response.success {
        if response.message.trim().is_empty() {
            Ok(format!(
                "Validation for column '{}' saved successfully.",
                draft.target_column
            ))
        } else {
            Ok(response.message)
        }
    } else {
        Err(anyhow!(
            "Server failed to save validation: {}",
            response.message
        ))
    }
}

pub fn handle_save_side_effect(
    draft: AddValidationState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut InputOrchestrator,
) {
    orchestrator.apply_focus_intent(FocusIntent::ShowLoading {
        title: "Saving".to_string(),
        message: "Please wait...".to_string(),
    });

    let Ok(save_draft) = SaveValidationDraft::try_from(&draft) else {
        state.interaction.command_message = "Save failed: No target table selected.".to_string();
        return;
    };

    let sender = state.interaction.save_validation_result_sender.clone();
    let mut grpc_client = grpc.clone();

    tokio::spawn(async move {
        let result = handle_save_validation_action(&mut grpc_client, save_draft).await;
        let _ = sender.send(result).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_injects_target_column_into_validation() {
        let validation = parse_field_validation_json(
            r#"{
              "required": true,
              "limits": {
                "min": 1,
                "max": 8,
                "count_mode": "CHARS"
              }
            }"#,
            "psc",
        )
        .expect("validation should parse");

        assert_eq!(validation.data_key, "psc");
        assert!(validation.required);
        assert_eq!(validation.limits.expect("limits should exist").max, 8);
    }
}
