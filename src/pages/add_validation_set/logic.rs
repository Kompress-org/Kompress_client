use crate::buffer::AppView;
use crate::executor::action::AppAction;
use crate::focus_manager::{
    ClientFocusManager, FocusIntent, FocusManagerExt, FocusTarget, Focusable,
};
use crate::pages::add_validation::logic::{
    build_field_validation, load_state_from_field_validation,
};
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::pages::add_validation_rule::logic::format_rule_preview_text;
use crate::pages::add_validation_rule_picker::data::{
    RuleTemplate, RuleVisualKind, rule_template_for_visual_kind,
};
use crate::pages::add_validation_set::data::{AddValidationSetDeleteTarget, AddValidationSetState};
use crate::pages::add_validation_set::state::{
    ADD_VALIDATION_SET_SETS_SECTION, AddValidationSetLibraryEntryKind, AddValidationSetPageState,
    selected_library_entry_from_picker,
};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Result, anyhow};
use common::proto::komp_ac::table_validation::{
    DeleteValidationRuleRequest, DeleteValidationSetRequest, UpsertValidationSetRequest,
    ValidationRuleDefinition, ValidationSetDefinition, ValidationSetRuleItem,
    validation_set_rule_item,
};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct SaveValidationSetDraft {
    pub profile_name: String,
    pub name: String,
    pub description: Option<String>,
    pub rule_items: Vec<ValidationSetRuleItem>,
}

#[derive(Debug, Clone)]
pub struct RuleItemPreviewData {
    pub template: &'static RuleTemplate,
    pub draft: AddValidationRuleState,
}

pub fn toggle_library_search(
    page: &mut AddValidationSetPageState,
    orchestrator: &mut ClientFocusManager,
) {
    if matches!(orchestrator.current_target(), Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))) {
        orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
        return;
    }

    let picker = page.build_library_picker();
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_picker(picker));
}

pub fn select_library_search_result(
    page: &mut AddValidationSetPageState,
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
) {
    let selected_entry = orchestrator
        .with_picker(selected_library_entry_from_picker)
        .flatten();

    let Some(entry) = selected_entry else {
        state.interaction.command_message = crate::tr!("status-nothing-selected-set");
        return;
    };

    if page.new_set_draft_active {
        if matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            let item = page.focus_draft_global_rule_entry(entry).unwrap_or(0);
            orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
            orchestrator.apply_client_focus_intent(
                crate::focus_manager::register_page_and_enter_section(
                    page.focus_targets(),
                    ADD_VALIDATION_SET_SETS_SECTION,
                    page.draft_rule_item_count(),
                    item,
                ),
            );
        }
    } else {
        page.toggle_library_entry(entry);
        let item = page.focus_library_entry(entry).unwrap_or(0);
        orchestrator.apply_client_focus_intent(FocusIntent::ClearOverlay);
        orchestrator.apply_client_focus_intent(
            crate::focus_manager::register_page_and_enter_section(
                page.focus_targets(),
                ADD_VALIDATION_SET_SETS_SECTION,
                page.library_item_count(),
                item,
            ),
        );
    }
}

pub fn return_inline_validation_rule_to_set(
    state: &mut AppState,
    draft: AddValidationRuleState,
) -> Option<AppAction> {
    let Some(mut set_draft) = state.pending_validation_set_draft.take() else {
        state.interaction.command_message = crate::tr!("status-no-set-draft-waiting");
        return None;
    };

    match crate::pages::add_validation_rule::logic::build_inline_rule_item(
        &draft,
        set_draft.rule_items.len(),
    ) {
        Ok(item) => {
            set_draft.append_rule_item(item);
            let profile_name = set_draft.profile_name.clone();
            state.pending_validation_set_draft = Some(set_draft);
            Some(AppAction::ReplaceCurrentBuffer(
                AppView::AddValidationSet { profile_name },
            ))
        }
        Err(error) => {
            state.interaction.command_message = format!("Failed to add private rule: {}", error);
            None
        }
    }
}

impl TryFrom<&AddValidationSetState> for SaveValidationSetDraft {
    type Error = anyhow::Error;

    fn try_from(value: &AddValidationSetState) -> Result<Self> {
        let name = value.set_name_input.trim();
        if name.is_empty() {
            return Err(anyhow!(crate::tr!("error-set-name-empty")));
        }

        let description = value.description_input.trim();
        let mut rule_items = value.rule_items.clone();
        if !value.current_item_is_blank() {
            rule_items.push(build_current_rule_item(value, rule_items.len())?);
        }

        if rule_items.is_empty() {
            return Err(anyhow!(crate::tr!("error-set-needs-one-rule")));
        }

        for (position, item) in rule_items.iter_mut().enumerate() {
            item.position = position as i32;
        }

        Ok(Self {
            profile_name: value.profile_name.clone(),
            name: name.to_string(),
            description: (!description.is_empty()).then(|| description.to_string()),
            rule_items,
        })
    }
}

pub fn validate_rule_items_for_save(
    state: &AddValidationSetState,
    rule_items: &[ValidationSetRuleItem],
) -> Result<()> {
    let mut seen_global_names = HashSet::new();
    let mut seen_global_ids = HashSet::new();
    let mut has_character_limits = false;
    let mut has_allowed_values = false;
    let mut has_display_mask = false;

    for item in rule_items {
        let validation = match item.source.as_ref() {
            Some(validation_set_rule_item::Source::GlobalRuleName(rule_name)) => {
                if !seen_global_names.insert(rule_name.clone()) {
                    return Err(anyhow!(crate::tr!(
                        "validation-set-duplicate-rule",
                        "name" => rule_name.clone()
                    )));
                }
                resolve_global_rule_validation_by_name(state, rule_name)?
            }
            Some(validation_set_rule_item::Source::GlobalRuleId(rule_id)) => {
                if !seen_global_ids.insert(*rule_id) {
                    return Err(anyhow!(crate::tr!(
                        "validation-set-duplicate-rule-id",
                        "id" => *rule_id as i64
                    )));
                }
                resolve_global_rule_validation_by_id(state, *rule_id)?
            }
            Some(validation_set_rule_item::Source::InlineValidation(validation)) => validation,
            None => {
                return Err(anyhow!(crate::tr!("error-set-needs-rule-source")));
            }
        };

        if validation.limits.is_some() {
            ensure_singleton_rule("character_limits", &mut has_character_limits)?;
        }
        if validation.allowed_values.is_some() {
            ensure_singleton_rule("allowed_values", &mut has_allowed_values)?;
        }
        if validation.mask.is_some() {
            ensure_singleton_rule("display_mask", &mut has_display_mask)?;
        }
    }

    Ok(())
}

fn ensure_singleton_rule(field_name: &'static str, already_seen: &mut bool) -> Result<()> {
    if *already_seen {
        return Err(anyhow!(
            "Validation set contains conflicting rules: validation set contains more than one rule configuring {}",
            field_name
        ));
    }

    *already_seen = true;
    Ok(())
}

fn resolve_global_rule_validation_by_name<'a>(
    state: &'a AddValidationSetState,
    rule_name: &str,
) -> Result<&'a common::proto::komp_ac::table_validation::FieldValidation> {
    let rule = state
        .reusable_rules
        .iter()
        .find(|rule| rule.name == rule_name)
        .ok_or_else(|| {
            anyhow!(crate::tr!("error-global-rule-not-loaded", "name" => format!("{}", rule_name)))
        })?;

    resolve_global_rule_validation(rule)
}

fn resolve_global_rule_validation_by_id(
    state: &AddValidationSetState,
    rule_id: i64,
) -> Result<&common::proto::komp_ac::table_validation::FieldValidation> {
    let rule = state
        .reusable_rules
        .iter()
        .find(|rule| rule.id == Some(rule_id))
        .ok_or_else(|| {
            anyhow!(crate::tr!("error-global-rule-id-not-loaded", "id" => format!("{}", rule_id)))
        })?;

    resolve_global_rule_validation(rule)
}

fn resolve_global_rule_validation(
    rule: &ValidationRuleDefinition,
) -> Result<&common::proto::komp_ac::table_validation::FieldValidation> {
    rule.validation.as_ref().ok_or_else(|| {
        anyhow!(crate::tr!("error-global-rule-no-payload", "name" => rule.name.clone()))
    })
}

pub fn build_current_rule_item(
    state: &AddValidationSetState,
    position: usize,
) -> Result<ValidationSetRuleItem> {
    let source = match state.source_input.trim().to_lowercase().as_str() {
        "" | "global" | "global_rule" | "global reusable rule" => {
            let rule_name = state.global_rule_name_input.trim();
            if rule_name.is_empty() {
                return Err(anyhow!(crate::tr!("error-global-rule-name-required")));
            }
            validation_set_rule_item::Source::GlobalRuleName(rule_name.to_string())
        }
        "inline" | "private" | "inline_rule" | "inline/private rule" => {
            let mut validation_state = state.validation.clone();
            validation_state.target_column.clear();
            let mut validation = build_field_validation(&validation_state)?;
            validation.data_key.clear();
            validation_set_rule_item::Source::InlineValidation(validation)
        }
        other => {
            return Err(anyhow!(
                "Rule Source '{}' is invalid. Use global or inline.",
                other
            ));
        }
    };

    let item_name = state.item_name_input.trim();
    let item_description = state.item_description_input.trim();
    let name = if item_name.is_empty() {
        match &source {
            validation_set_rule_item::Source::GlobalRuleName(rule_name) => Some(rule_name.clone()),
            validation_set_rule_item::Source::GlobalRuleId(rule_id) => Some(rule_id.to_string()),
            validation_set_rule_item::Source::InlineValidation(_) => None,
        }
    } else {
        Some(item_name.to_string())
    };

    Ok(ValidationSetRuleItem {
        position: position as i32,
        name,
        description: (!item_description.is_empty()).then(|| item_description.to_string()),
        source: Some(source),
    })
}

pub fn format_set_preview_text(state: &AddValidationSetState) -> String {
    let mut lines = vec![
        "Profile: global".to_string(),
        format!("Set name: {}", state.set_name_input.trim()),
    ];

    if !state.description_input.trim().is_empty() {
        lines.push(format!("Description: {}", state.description_input.trim()));
    }

    lines.push(String::new());
    lines.push("Existing validation sets".to_string());
    if state.validation_set_names.is_empty() {
        lines.push("No sets loaded.".to_string());
    } else {
        lines.extend(
            state
                .validation_set_names
                .iter()
                .map(|name| format!("- {}", name)),
        );
    }

    lines.push(String::new());
    lines.push("Global reusable rules".to_string());
    if state.reusable_rule_names.is_empty() {
        lines.push("No global rules loaded.".to_string());
    } else {
        lines.extend(
            state
                .reusable_rule_names
                .iter()
                .map(|name| format!("- {}", name)),
        );
    }

    lines.push(String::new());
    lines.push("Committed rule items".to_string());
    let summaries = state.committed_items_summary();
    if summaries.is_empty() {
        lines.push("No committed items yet.".to_string());
    } else {
        lines.extend(summaries);
    }

    match SaveValidationSetDraft::try_from(state) {
        Ok(draft) => {
            lines.push(String::new());
            lines.push("UpsertValidationSet payload".to_string());
            let definition = ValidationSetDefinition {
                name: draft.name,
                description: draft.description,
                rule_items: draft.rule_items,
                resolved_validation: None,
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

pub fn format_rule_item_preview_text(
    state: &AddValidationSetState,
    item: &ValidationSetRuleItem,
) -> String {
    match build_rule_item_preview_data(state, item) {
        Ok(preview) => format_rule_preview_text(&preview.draft),
        Err(error) => format!(
            "Profile: {}\nScope: set only\nRule name: {}\n\nPreview unavailable: {}",
            if state.profile_name.trim().is_empty() {
                "global"
            } else {
                state.profile_name.as_str()
            },
            preview_rule_name(item),
            error
        ),
    }
}

pub fn build_rule_item_preview_data(
    state: &AddValidationSetState,
    item: &ValidationSetRuleItem,
) -> Result<RuleItemPreviewData> {
    let mut rule_state = AddValidationRuleState::new(state.profile_name.clone(), true, true);
    rule_state.rule_name_input = preview_rule_name(item);
    rule_state.description_input = item.description.clone().unwrap_or_default();

    let validation = resolve_rule_item_validation(state, item)?;
    let visual_kind = infer_rule_visual_kind(validation);
    rule_state.set_visual_kind(visual_kind);
    let _ = load_state_from_field_validation(&mut rule_state.validation, validation);
    rule_state.has_unsaved_changes = false;
    rule_state.validation.has_unsaved_changes = false;

    Ok(RuleItemPreviewData {
        template: rule_template_for_visual_kind(visual_kind),
        draft: rule_state,
    })
}

fn preview_rule_name(item: &ValidationSetRuleItem) -> String {
    item.name
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| match item.source.as_ref() {
            Some(validation_set_rule_item::Source::GlobalRuleName(rule_name)) => rule_name.clone(),
            Some(validation_set_rule_item::Source::GlobalRuleId(rule_id)) => rule_id.to_string(),
            Some(validation_set_rule_item::Source::InlineValidation(_)) => "(unnamed)".to_string(),
            None => "(unnamed)".to_string(),
        })
}

fn resolve_rule_item_validation<'a>(
    state: &'a AddValidationSetState,
    item: &'a ValidationSetRuleItem,
) -> Result<&'a common::proto::komp_ac::table_validation::FieldValidation> {
    match item.source.as_ref() {
        Some(validation_set_rule_item::Source::GlobalRuleName(rule_name)) => {
            resolve_global_rule_validation_by_name(state, rule_name)
        }
        Some(validation_set_rule_item::Source::GlobalRuleId(rule_id)) => {
            resolve_global_rule_validation_by_id(state, *rule_id)
        }
        Some(validation_set_rule_item::Source::InlineValidation(validation)) => Ok(validation),
        None => Err(anyhow!(crate::tr!("error-set-needs-rule-source"))),
    }
}

fn infer_rule_visual_kind(
    validation: &common::proto::komp_ac::table_validation::FieldValidation,
) -> RuleVisualKind {
    if validation.mask.is_some() {
        return RuleVisualKind::Mask;
    }
    if validation.allowed_values.is_some() {
        return RuleVisualKind::AllowedValues;
    }
    if validation.pattern.is_some() {
        return RuleVisualKind::Character;
    }
    if validation.external_validation_enabled {
        return RuleVisualKind::External;
    }
    if let Some(limits) = &validation.limits {
        if validation.required && limits.min <= 1 && limits.max == 0 {
            return RuleVisualKind::Required;
        }
        return RuleVisualKind::Length;
    }
    if validation.required {
        return RuleVisualKind::Required;
    }

    RuleVisualKind::Required
}

pub async fn handle_save_validation_set_action(
    grpc_client: &mut GrpcClient,
    draft: SaveValidationSetDraft,
) -> Result<String> {
    let request = UpsertValidationSetRequest {
        profile_name: String::new(),
        set: Some(ValidationSetDefinition {
            name: draft.name.clone(),
            description: draft.description,
            rule_items: draft.rule_items,
            resolved_validation: None,
        }),
    };

    let response = grpc_client.upsert_validation_set(request).await?;
    if response.success {
        if response.message.trim().is_empty() {
            Ok(format!("Validation set '{}' saved.", draft.name))
        } else {
            Ok(response.message)
        }
    } else {
        Err(anyhow!(response.message))
    }
}

pub async fn handle_delete_validation_set_library_items_action(
    grpc_client: &mut GrpcClient,
    targets: Vec<AddValidationSetDeleteTarget>,
) -> Result<String> {
    let mut messages = Vec::new();
    for target in targets {
        match target {
            AddValidationSetDeleteTarget::ValidationSet { name } => {
                let response = grpc_client
                    .delete_validation_set(DeleteValidationSetRequest {
                        profile_name: String::new(),
                        name,
                    })
                    .await?;
                if response.success {
                    messages.push(response.message);
                } else {
                    return Err(anyhow!(response.message));
                }
            }
            AddValidationSetDeleteTarget::GlobalRule { name } => {
                let response = grpc_client
                    .delete_validation_rule(DeleteValidationRuleRequest {
                        profile_name: String::new(),
                        name,
                    })
                    .await?;
                if response.success {
                    messages.push(response.message);
                } else {
                    return Err(anyhow!(response.message));
                }
            }
        }
    }

    Ok(messages.join("\n"))
}

pub fn handle_save_side_effect(
    draft: AddValidationSetState,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("loading-saving-title"),
        crate::tr!("loading-please-wait"),
    ));

    let save_draft = match SaveValidationSetDraft::try_from(&draft) {
        Ok(draft) => draft,
        Err(error) => {
            state.interaction.command_message =
                crate::tr!("status-save-failed", "error" => error.to_string());
            return;
        }
    };

    let sender = state.interaction.save_validation_result_sender.clone();
    let mut grpc_client = grpc.clone();

    tokio::spawn(async move {
        let result = handle_save_validation_set_action(&mut grpc_client, save_draft).await;
        let _ = sender.send(result).await;
    });
}

pub fn handle_delete_side_effect(
    targets: Vec<AddValidationSetDeleteTarget>,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut ClientFocusManager,
) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::show_loading(
        crate::tr!("dialog-remove-error-title"),
        crate::tr!("loading-please-wait"),
    ));

    let sender = state.interaction.save_validation_result_sender.clone();
    state.interaction.pending_validation_delete_result = true;
    let mut grpc_client = grpc.clone();

    tokio::spawn(async move {
        let result =
            handle_delete_validation_set_library_items_action(&mut grpc_client, targets).await;
        let _ = sender.send(result).await;
    });
}
