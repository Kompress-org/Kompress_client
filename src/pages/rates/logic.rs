use super::state::{ConfirmedPreview, PendingConversion, RatePage, conversion_options, money_label};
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

#[derive(Debug, Clone, Copy)]
pub enum Origin { Field, Posting }

/// Open the rate screen for the form's row, or say why there is nothing to choose.
pub fn open(state: &mut AppState, grpc: &mut GrpcClient, path: String, origin: Origin) -> Option<AppAction> {
    let form = state.form_state_for_path_ref(&path)?;
    if form.conversions.is_empty() {
        state.interaction.command_message = crate::tr!("rate-not-available");
        return None;
    }
    let field = state.editor_for_path_ref(&path)?.current_field();
    if matches!(origin, Origin::Field) && !form.conversions.iter().any(|conversion| conversion.amount == Some(field) || conversion.converted == Some(field)) {
        state.interaction.command_message = crate::tr!("rate-select-amount");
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
    if pending.is_empty() {
        state.interaction.command_message = crate::tr!("rate-nothing-to-convert");
        return None;
    }
    let date_order = state.form_state_for_path_ref(&path)?.jiff_date_order;
    let page = RatePage::new(
        path.clone(),
        profile,
        settings.accounting_currency,
        pending,
        date_order,
    );
    state.rate_choices.pages.insert(path.clone(), page);
    Some(AppAction::Navigate(AppView::RateChoice { form_path: path }))
}

fn preview_rows(
    item: &PendingConversion,
    result: &PreviewDirectConversionResponse,
    accounting_currency: &str,
) -> Vec<(String, String)> {
    let mut rows = vec![
        (item.label.clone(), money_label(&item.original)),
        (crate::tr!("conversion-info-source"), result.source_id.clone()),
        (crate::tr!("conversion-info-method"), result.determination_method.clone()),
        (crate::tr!("conversion-info-basis-date"), item.basis_date.clone()),
    ];
    if let Some(converted) = &result.converted {
        rows.push((crate::tr!("conversion-info-converted"), money_label(converted)));
    }
    if let (Some(accounting), Some(foreign)) = (&result.accounting_units, &result.foreign_units) {
        rows.push((crate::tr!("conversion-info-rate"), format!(
            "{accounting} {accounting_currency} = {foreign} {}",
            result.foreign_currency.as_deref().unwrap_or_default()
        )));
    }
    if let Some(date) = &result.rate_date {
        rows.push((crate::tr!("conversion-info-rate-date"), date.clone()));
    }
    rows
}

async fn preview(
    grpc: &mut GrpcClient,
    profile: &str,
    pending: &[PendingConversion],
    selection: &ExchangeRateSelection,
    accounting_currency: &str,
) -> anyhow::Result<Vec<(String, String)>> {
    let mut rows = Vec::with_capacity(pending.len());
    for item in pending {
        let result = grpc
            .preview_direct_conversion(PreviewDirectConversionRequest {
                original: Some(item.original.clone()),
                conversion_basis_date: item.basis_date.clone(),
                profile_name: profile.to_string(),
                exchange_rate_selection: Some(selection.clone()),
                target_currency: Some(item.target_currency.clone()),
            })
            .await?;
        rows.extend(preview_rows(item, &result, accounting_currency));
    }
    if rows.is_empty() {
        rows.push((crate::tr!("conversion-info-status"), crate::tr!("rate-nothing-to-convert")));
    }
    if !selection.reason.is_empty() {
        rows.push((crate::tr!("conversion-info-reason"), selection.reason.clone()));
    }
    Ok(rows)
}

/// The first save previews; saving again unchanged chooses the rate for a normal row save.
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
                &page.accounting_currency,
            ))
        });
        match result {
            Ok(rows) => page.preview = Some(ConfirmedPreview { selection, rows }),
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
    form.has_unsaved_changes = true;
    form.bump_edit_version();
    Outcome::Confirmed
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::common::Money;

    #[test]
    fn rates_preview_has_label_value_rows_for_each_detail() {
        let item = PendingConversion {
            label: "Amount".into(),
            original: Money { amount: "2500".into(), currency: "CZK".into() },
            target_currency: "EUR".into(),
            basis_date: "2026-11-02".into(),
        };
        let result = PreviewDirectConversionResponse {
            converted: Some(Money { amount: "100".into(), currency: "EUR".into() }),
            source_id: "ecb".into(),
            determination_method: "manual".into(),
            rate_date: Some("2026-10-30".into()),
            accounting_units: Some("1".into()),
            foreign_units: Some("25".into()),
            foreign_currency: Some("CZK".into()),
            ..Default::default()
        };
        assert_eq!(preview_rows(&item, &result, "EUR"), vec![
            ("Amount".into(), "2500.00 CZK".into()),
            (crate::tr!("conversion-info-source"), "ecb".into()),
            (crate::tr!("conversion-info-method"), "manual".into()),
            (crate::tr!("conversion-info-basis-date"), "2026-11-02".into()),
            (crate::tr!("conversion-info-converted"), "100.00 EUR".into()),
            (crate::tr!("conversion-info-rate"), "1 EUR = 25 CZK".into()),
            (crate::tr!("conversion-info-rate-date"), "2026-10-30".into()),
        ]);
    }
}
