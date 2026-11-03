use super::state::{ConfirmedPreview, PendingConversion, RatePage, conversion_options};
use super::widgets::Action;
use crate::{
    buffer::AppView, executor::action::AppAction, services::grpc_client::GrpcClient,
    state::app::state::AppState,
};
use common::proto::komp_ac::exchange_rates::{
    ExchangeRateSelection, PreviewDirectConversionRequest, PreviewDirectConversionResponse,
};

/// What pressing a key on the rate screen led to.
pub enum Outcome {
    Stay,
    Cancelled,
    /// The options are on the form: its save can run now.
    Confirmed,
}

/// Open the rate screen for the form's row, or say why there is nothing to choose.
pub fn open(state: &mut AppState, grpc: &mut GrpcClient, path: String) -> Option<AppAction> {
    let form = state.form_state_for_path_ref(&path)?;
    if form.conversions.is_empty() {
        state.interaction.command_message = crate::tr!("rate-not-available");
        return None;
    }
    if !form.has_unsaved_changes {
        state.interaction.command_message = crate::tr!("rate-no-changes");
        return None;
    }
    let profile = form.profile_name.clone();
    let settings = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current()
            .block_on(grpc.get_profile_exchange_rate_settings(profile.clone()))
    });
    let settings = match settings {
        Ok(settings) => settings,
        Err(error) => {
            state.interaction.command_message = format!("{error:#}");
            return None;
        }
    };
    let pending = state
        .form_state_for_path_ref(&path)?
        .pending_conversions(&settings.accounting_currency);
    let page = RatePage::new(
        path.clone(),
        profile,
        settings.accounting_currency,
        pending,
    );
    state.rate_choices.pages.insert(path.clone(), page);
    Some(AppAction::Navigate(AppView::RateChoice { form_path: path }))
}

fn preview_line(item: &PendingConversion, result: &PreviewDirectConversionResponse) -> String {
    let converted = result.converted.as_ref().map_or_else(String::new, |money| {
        format!("{} {}", money.amount, money.currency)
    });
    let foreign = result.foreign_currency.as_deref().unwrap_or_default();
    let rate = match (&result.accounting_units, &result.foreign_units) {
        (Some(accounting), Some(units)) => format!(" · {accounting} = {units} {foreign}"),
        _ => String::new(),
    };
    let date = result
        .rate_date
        .as_deref()
        .map_or_else(String::new, |date| format!(" · {date}"));
    format!(
        "{}: {} {} → {converted}{rate} · {}{date}",
        item.label, item.original.amount, item.original.currency, result.source_id
    )
}

async fn preview(
    grpc: &mut GrpcClient,
    profile: &str,
    pending: &[PendingConversion],
    selection: &ExchangeRateSelection,
) -> anyhow::Result<Vec<String>> {
    let mut lines = Vec::with_capacity(pending.len());
    for item in pending {
        let result = grpc
            .preview_direct_conversion(PreviewDirectConversionRequest {
                original: Some(item.original.clone()),
                conversion_basis_date: item.basis_date.clone(),
                profile_name: profile.to_string(),
                exchange_rate_selection: Some(selection.clone()),
            })
            .await?;
        lines.push(preview_line(item, &result));
    }
    if lines.is_empty() {
        lines.push(crate::tr!("rate-nothing-to-convert"));
    }
    Ok(lines)
}

/// The first save previews; saving again unchanged commits the row with that rate.
pub fn handle(path: &str, action: Action, state: &mut AppState, grpc: &mut GrpcClient) -> Outcome {
    if action == Action::Cancel {
        state.rate_choices.pages.remove(path);
        return Outcome::Cancelled;
    }
    let Some(page) = state.rate_choices.pages.get_mut(path) else {
        return Outcome::Cancelled;
    };
    page.error = None;
    let selection = match page.editor.data_provider().selection() {
        Ok(selection) => selection,
        Err(message) => {
            page.error = Some(message);
            return Outcome::Stay;
        }
    };
    if !page.fresh(&selection) {
        let result = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(preview(
                grpc,
                &page.profile,
                &page.pending,
                &selection,
            ))
        });
        match result {
            Ok(lines) => page.preview = Some(ConfirmedPreview { selection, lines }),
            Err(error) => {
                page.preview = None;
                page.error = Some(format!("{error:#}"));
            }
        }
        return Outcome::Stay;
    }
    let options = match conversion_options(&selection) {
        Ok(options) => options,
        Err(message) => {
            page.error = Some(message);
            return Outcome::Stay;
        }
    };
    state.rate_choices.pages.remove(path);
    let Some(form) = state.form_state_for_path(path) else {
        return Outcome::Cancelled;
    };
    form.conversion_options = Some(options);
    Outcome::Confirmed
}
