use super::{
    model,
    state::{FieldKey, Key, PageState},
};
use crate::{
    focus_manager::{ClientFocusManager, FocusManagerExt},
    navigation::{Page, Router},
    picker::{ClientPickerMode, PickerData, PickerEntry},
    services::grpc_client::GrpcClient,
    state::app::state::AppState,
};
use anyhow::{Context, Result, bail};
use tui_pages::canvas::DataProvider;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub field: FieldKey,
    pub value: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextData {
    pub profile: String,
    pub template: i64,
    pub choices: Vec<Choice>,
}

fn build(profile: &str, template: i64, rows: Vec<(String, Choice)>) -> PickerData {
    let (entries, choices) = rows
        .into_iter()
        .map(|(label, choice)| (PickerEntry::new(label, vec![]), choice))
        .unzip();
    let mut picker = PickerData::with_entries(entries).single_pane();
    picker.title = Some(crate::tr!("posting-template-select"));
    picker.query_placeholder = crate::tr!("posting-template-search");
    picker.set_mode(ClientPickerMode::PostingTemplates(ContextData {
        profile: profile.into(),
        template,
        choices,
    }));
    picker
}

pub async fn templates(grpc: &mut GrpcClient, profile: &str) -> Result<super::state::ListState> {
    let response = grpc
        .search(
            profile.into(),
            Some("post_templates".into()),
            String::new(),
            vec![],
            Vec::new(),
            Vec::new(),
            Some(200),
            None,
            None,
        )
        .await?;
    let mut rows = Vec::new();
    for hit in response.hits {
        let value: serde_json::Value = serde_json::from_str(&hit.content_json)?;
        if model::active(&value["active"]) {
            let label = value["name"]
                .as_str()
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| hit.id.to_string());
            rows.push((hit.id, label));
        }
    }
    Ok(super::state::ListState::new(rows))
}

pub async fn field(grpc: &mut GrpcClient, key: &Key, page: &PageState) -> Result<PickerData> {
    use common::proto::kompress::posting_templates::PostingTemplateInputKind as Kind;
    let field = &page.editor.data_provider().fields[page.editor.current_field()];
    let FieldKey::Input(index) = field.key else {
        bail!("{}", crate::tr!("posting-template-no-picker"));
    };
    let input = &page.description.inputs[index];
    let rows = match input.kind {
        Kind::Account => {
            let response = grpc
                .search_table(common::proto::kompress::structured_search::SearchTableRequest {
                    profile_name: key.0.clone(),
                    table_name: "ledger_accounts".into(),
                    text_query: Some(field.value.trim().into()),
                    limit: Some(200),
                    ..Default::default()
                })
                .await?;
            let mut seen = std::collections::HashSet::new();
            let mut rows = Vec::new();
            for hit in response.hits {
                let content: serde_json::Value = serde_json::from_str(&hit.content_json)?;
                let path = hit
                    .row_display_values
                    .first()
                    .map(String::as_str)
                    .or_else(|| content["account"].as_str())
                    .unwrap_or("")
                    .trim();
                if !path.is_empty() && seen.insert(path.to_owned()) {
                    rows.push((
                        path.into(),
                        Choice {
                            field: field.key,
                            value: path.into(),
                        },
                    ));
                }
            }
            rows
        }
        Kind::Record if input.linked_table_id.is_some() => {
            let catalog = grpc.get_table_catalog(Some(key.0.clone())).await?;
            let table = catalog
                .tables
                .iter()
                .find(|table| Some(table.id) == input.linked_table_id)
                .context(crate::tr!("posting-template-table-missing"))?;
            let response = grpc
                .search(
                    key.0.clone(),
                    Some(table.name.clone()),
                    String::new(),
                    vec![],
                    Vec::new(),
                    Vec::new(),
                    Some(200),
                    None,
                    None,
                )
                .await?;
            response
                .hits
                .into_iter()
                .map(|hit| {
                    let label = crate::link_display::link_display(
                        &crate::link_display::hit_display_parts(&hit),
                        hit.id,
                    );
                    (
                        label,
                        Choice {
                            field: field.key,
                            value: hit.id.to_string(),
                        },
                    )
                })
                .collect()
        }
        _ => bail!("{}", crate::tr!("posting-template-no-picker")),
    };
    Ok(build(&key.0, key.1, rows))
}

pub fn is_posting_templates(picker: &PickerData) -> bool {
    matches!(
        picker.mode_ref(),
        Some(ClientPickerMode::PostingTemplates(_))
    )
}

pub fn activate(state: &mut AppState, focus: &mut ClientFocusManager, router: &Router) {
    let selection = focus
        .with_picker(|picker| {
            let ClientPickerMode::PostingTemplates(context) = picker.mode_ref()? else {
                return None;
            };
            Some((
                context.clone(),
                context
                    .choices
                    .get(picker.rows.selected_source_index()?)?
                    .clone(),
            ))
        })
        .flatten();
    let Some((context, choice)) = selection else {
        return;
    };
    focus.apply_client_focus_intent(tui_pages::FocusIntent::ClearOverlay);
    let key = (context.profile, context.template);
    let page = state
        .posting_templates
        .pages
        .get_mut(&key)
        .filter(|_| matches!(&router.current, Page::PostingTemplate(current) if current == &key));
    let index = page.as_ref().and_then(|page| {
        page.editor
            .data_provider()
            .fields
            .iter()
            .position(|candidate| candidate.key == choice.field)
    });
    match (page, index) {
        (Some(page), Some(index)) => {
            page.editor
                .data_provider_mut()
                .set_field_value(index, choice.value);
        }
        _ => state.interaction.command_message = crate::tr!("posting-template-closed"),
    }
}
