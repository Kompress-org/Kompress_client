use crate::dialog::state::DialogData;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
use crate::pages::add_validation::logic::build_field_validation;
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::ui::handlers::context::DialogPurpose;
use anyhow::{Result, anyhow};
use common::proto::kompress::table_validation::{
    FieldValidation, UpsertValidationRuleRequest, ValidationRuleDefinition, ValidationSetRuleItem,
    validation_set_rule_item,
};

#[derive(Debug, Clone)]
pub struct SaveValidationRuleDraft {
    pub profile_name: String,
    pub name: String,
    pub description: Option<String>,
    pub validation: FieldValidation,
}

impl TryFrom<&AddValidationRuleState> for SaveValidationRuleDraft {
    type Error = anyhow::Error;

    fn try_from(value: &AddValidationRuleState) -> Result<Self> {
        let name = value.rule_name_input.trim();
        if name.is_empty() {
            return Err(anyhow!(crate::tr!("error-rule-name-empty")));
        }

        let description = value.description_input.trim();
        let mut validation_state = value.validation.clone();
        validation_state.target_column.clear();
        let mut validation = build_field_validation(&validation_state)?;
        validation.data_key.clear();

        Ok(Self {
            profile_name: value.profile_name.clone(),
            name: name.to_string(),
            description: (!description.is_empty()).then(|| description.to_string()),
            validation,
        })
    }
}

pub fn build_inline_rule_item(
    value: &AddValidationRuleState,
    position: usize,
) -> Result<ValidationSetRuleItem> {
    let draft = SaveValidationRuleDraft::try_from(value)?;
    Ok(ValidationSetRuleItem {
        position: position as i32,
        name: Some(draft.name),
        description: draft.description,
        source: Some(validation_set_rule_item::Source::InlineValidation(
            draft.validation,
        )),
    })
}

pub fn format_rule_preview_text(state: &AddValidationRuleState) -> String {
    let profile_label = if state.profile_name.trim().is_empty() {
        "global".to_string()
    } else {
        state.profile_name.clone()
    };
    let mut lines = vec![
        format!("Profile: {}", profile_label),
        format!(
            "Scope: {}",
            if state.set_local {
                "set only"
            } else {
                "global"
            }
        ),
        format!("Rule name: {}", state.rule_name_input.trim()),
    ];

    if !state.description_input.trim().is_empty() {
        lines.push(format!("Description: {}", state.description_input.trim()));
    }

    match SaveValidationRuleDraft::try_from(state) {
        Ok(draft) => {
            lines.push(String::new());
            if state.set_local {
                lines.push("Inline ValidationSetRuleItem payload".to_string());
                let item = ValidationSetRuleItem {
                    position: 0,
                    name: Some(draft.name),
                    description: draft.description,
                    source: Some(validation_set_rule_item::Source::InlineValidation(
                        draft.validation,
                    )),
                };
                match serde_json::to_string_pretty(&item) {
                    Ok(json) => lines.push(json),
                    Err(error) => lines.push(format!("Failed to render JSON preview: {}", error)),
                }
            } else {
                lines.push("UpsertValidationRule payload".to_string());
                let definition = ValidationRuleDefinition {
                    id: None,
                    name: draft.name,
                    description: draft.description,
                    validation: Some(draft.validation),
                };
                match serde_json::to_string_pretty(&definition) {
                    Ok(json) => lines.push(json),
                    Err(error) => lines.push(format!("Failed to render JSON preview: {}", error)),
                }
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
        profile_name: String::new(),
        rule: Some(ValidationRuleDefinition {
            id: None,
            name: draft.name.clone(),
            description: draft.description,
            validation: Some(draft.validation),
        }),
    };

    let response = grpc_client.upsert_validation_rule(request).await?;
    if response.success {
        if response.message.trim().is_empty() {
            Ok(crate::tr!("validation-rule-saved", "name" => draft.name.clone()))
        } else {
            Ok(response.message)
        }
    } else {
        let message = response.message.trim();
        if message.is_empty() {
            Err(anyhow!(crate::tr!(
                "validation-rule-save-failed",
                "name" => draft.name.clone()
            )))
        } else {
            Err(anyhow!(response.message))
        }
    }
}

pub fn handle_save_side_effect(
    draft: AddValidationRuleState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-saving-title"),
        crate::tr!("loading-please-wait"),
    ));

    let save_draft = match SaveValidationRuleDraft::try_from(&draft) {
        Ok(draft) => draft,
        Err(error) => {
            state.interaction.command_message =
                crate::tr!("status-save-failed", "error" => error.to_string());
            orchestrator.apply_client_focus_intent(crate::focus_manager::update_dialog(
                DialogData {
                    title: crate::tr!("dialog-save-error-title"),
                    message: error.to_string(),
                    buttons: vec![crate::tr!("common-ok")],
                    purpose: Some(DialogPurpose::LoginFailed),
                    is_loading: false,
                },
            ));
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
