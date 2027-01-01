use super::{
    model, picker,
    state::{Action, Key, ReviewedPosting},
};
use crate::{
    executor::action::AppAction,
    focus_manager::{ClientFocusManager, FocusManagerExt},
    services::grpc_client::GrpcClient,
    state::app::state::AppState,
};
use anyhow::{Context, ensure};

pub fn handle(
    key: Key,
    action: Action,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    focus: &mut ClientFocusManager,
) -> Option<AppAction> {
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(async {
            let page = state
                .posting_templates
                .pages
                .get_mut(&key)
                .context(crate::tr!("posting-template-closed"))?;
            match action {
                Action::Revert => {
                    page.reset(false);
                }
                Action::PickField => {
                    let data = picker::field(grpc, &key, page).await?;
                    focus.apply_client_focus_intent(crate::focus_manager::show_picker(data));
                }
                Action::Save => {
                    let request = page.request(&key);
                    model::validate(&request, &page.description)?;
                    if !page.fresh(&request) {
                        let preview = grpc.preview_posting_template(request.clone()).await?;
                        let reviewed = request.reviewed(&preview)?;
                        page.show(reviewed, model::preview(preview)?);
                        state.interaction.command_message =
                            crate::tr!("posting-template-save-again");
                    } else if let Some((reviewed, preview)) = &page.preview {
                        let message = format!(
                            "{}\n{}: {}\n{}: {} {}\n{}: {} {}",
                            page.description.raw.name,
                            crate::tr!("posting-template-rows"),
                            preview.document.rows.len(),
                            crate::tr!("posting-template-debit"),
                            preview.debit,
                            preview.currency,
                            crate::tr!("posting-template-credit"),
                            preview.credit,
                            preview.currency
                        );
                        state.posting_templates.confirm = Some((key, reviewed.clone()));
                        return Ok(Some(AppAction::ShowDialog {
                            title: crate::tr!("posting-template-post"),
                            message,
                            buttons: vec![
                                crate::tr!("common-cancel"),
                                crate::tr!("posting-template-post"),
                            ],
                            purpose: crate::ui::DialogPurpose::PostingTemplateApply,
                        }));
                    }
                }
            }
            focus.apply_client_focus_intent(crate::focus_manager::register_page(
                super::widgets::page_spec(state, &key),
            ));
            Ok::<_, anyhow::Error>(None)
        })
    });
    match result {
        Ok(action) => action,
        Err(error) => {
            state.interaction.command_message = format!("{error:#}");
            None
        }
    }
}

/// Whether the server answered that it posted nothing. Any other error can hide
/// a posting whose answer was lost, and repeats it unchanged.
pub(super) fn nothing_posted(error: &anyhow::Error) -> bool {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<tonic::Status>())
        .is_some_and(|status| {
            matches!(status.code(), tonic::Code::FailedPrecondition | tonic::Code::Aborted)
        })
}

/// Posts the preview the person confirmed. It is never replaced by another one
/// here: a refused preview has to be loaded, seen and confirmed again.
pub fn apply(
    key: Key,
    reviewed: ReviewedPosting,
    state: &mut AppState,
    grpc: &mut GrpcClient,
) -> Option<AppAction> {
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(async {
            let page = state
                .posting_templates
                .pages
                .get_mut(&key)
                .context(crate::tr!("posting-template-closed"))?;
            let request = page.request(&key);
            ensure!(
                page.reviewed(&request) == Some(&reviewed),
                "{}",
                crate::tr!("posting-template-stale")
            );
            model::validate(&request, &page.description)?;
            let operation = page.operation(&request);
            let response = match grpc.apply_posting_template(reviewed, &operation).await {
                Ok(response) => response,
                Err(error) => {
                    page.refused = nothing_posted(&error);
                    return Err(error);
                }
            };
            let table = page.description.raw.table_name.clone();
            page.reset(true);
            state.interaction.command_message = crate::tr!(
                "posting-template-posted",
                "rows" => response.inserted_ids.len().to_string(),
                "table" => table
            );
            crate::pages::accounting::logic::invalidate(state, &key.0);
            Ok::<_, anyhow::Error>(())
        })
    });
    if let Err(error) = result {
        state.interaction.command_message = format!("{error:#}");
    }
    None
}

pub async fn open_template(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    profile: String,
    id: i64,
) -> anyhow::Result<AppAction> {
    let key = (profile, id);
    // A draft in progress is kept; otherwise pick up edits to the template.
    if !state
        .posting_templates
        .pages
        .get(&key)
        .is_some_and(|page| page.dirty())
    {
        let raw = grpc
            .describe_posting_template(
                common::proto::kompress::posting_templates::DescribePostingTemplateRequest {
                    profile_name: key.0.clone(),
                    template_id: id,
                },
            )
            .await?;
        let page =
            super::state::PageState::new(raw.try_into()?, state.auth_state.timezone.as_deref());
        state.posting_templates.pages.insert(key.clone(), page);
    }
    Ok(AppAction::Navigate(
        crate::buffer::AppView::PostingTemplate {
            profile_name: key.0,
            template_id: id,
        },
    ))
}
