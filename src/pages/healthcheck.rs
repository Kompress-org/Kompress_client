use crate::{
    buffer::AppView,
    executor::action::AppAction,
    focus_manager::{ClientFocusManager, FocusManagerExt},
    picker::{ClientPickerMode, PickerData, PickerEntry},
    state::app::state::AppState,
};
use common::proto::kompress::exchange_rates::{ListWaitingConversionsResponse, WaitingReason};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingRecord {
    table: String,
    id: i64,
    column: String,
    amount: String,
    target: String,
    date: String,
    reason: WaitingReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    profile: String,
    choices: Vec<WaitingRecord>,
}

fn label(reason: WaitingReason) -> String {
    crate::i18n::lookup(match reason {
        WaitingReason::Publication => "healthcheck-publication",
        WaitingReason::Coverage => "healthcheck-coverage",
        WaitingReason::Unsupported => "healthcheck-unsupported",
        WaitingReason::MissingCustomRate => "healthcheck-custom",
        WaitingReason::Ready => "healthcheck-accept",
        WaitingReason::Owner => "healthcheck-owner",
        WaitingReason::Unspecified => "healthcheck-invalid",
    })
}

pub fn build(profile: &str, response: ListWaitingConversionsResponse) -> anyhow::Result<PickerData> {
    let mut entries = Vec::new();
    let mut choices = Vec::new();
    for row in response.rows {
        let reason = WaitingReason::try_from(row.reason)?;
        if reason == WaitingReason::Unspecified {
            anyhow::bail!(label(reason));
        }
        let amount = row.amount.as_ref().map(|money| {
            common::iso_money::money_from_proto(money)
                .map(|value| format!("{} {}", common::iso_money::money_text(&value), money.currency))
        }).transpose().map_err(anyhow::Error::msg)?.unwrap_or_default();
        entries.push(PickerEntry::new(
            format!(
                "{} / #{} / {} / {} → {} / {} / {}",
                row.table_name,
                row.record_id,
                row.amount_column_name,
                amount,
                row.target_currency,
                row.date,
                label(reason)
            ),
            vec![],
        ));
        choices.push(WaitingRecord {
            table: row.table_name,
            id: row.record_id,
            column: row.amount_column_name,
            amount,
            target: row.target_currency,
            date: row.date,
            reason,
        });
    }
    let mut picker = PickerData::with_entries(entries).single_pane();
    picker.title = Some(if choices.is_empty() {
        crate::tr!("healthcheck-ready")
    } else if response.has_more {
        crate::tr!("healthcheck-cut-off")
    } else {
        crate::tr!("healthcheck-title")
    });
    picker.query_placeholder = crate::tr!("healthcheck-search");
    picker.set_mode(ClientPickerMode::Healthcheck(Context {
        profile: profile.into(),
        choices,
    }));
    Ok(picker)
}

pub fn is_healthcheck(picker: &PickerData) -> bool {
    matches!(picker.mode_ref(), Some(ClientPickerMode::Healthcheck(_)))
}

fn selection(picker: &PickerData) -> Option<(&Context, &WaitingRecord)> {
    let ClientPickerMode::Healthcheck(context) = picker.mode_ref()? else {
        return None;
    };
    Some((
        context,
        context.choices.get(picker.rows.selected_source_index()?)?,
    ))
}

pub fn data_menu(picker: &PickerData) -> Option<(String, Vec<(String, String)>)> {
    if !is_healthcheck(picker) {
        return None;
    }
    let Some((_, row)) = selection(picker) else {
        return Some((crate::tr!("healthcheck-title"), Vec::new()));
    };
    let rows = vec![
        (crate::tr!("healthcheck-table"), row.table.clone()),
        (crate::tr!("healthcheck-record"), row.id.to_string()),
        (crate::tr!("healthcheck-column"), row.column.clone()),
        (crate::tr!("healthcheck-amount"), row.amount.clone()),
        (crate::tr!("healthcheck-target"), row.target.clone()),
        (crate::tr!("healthcheck-date"), row.date.clone()),
        (crate::tr!("conversion-info-status"), label(row.reason)),
    ];
    Some((crate::tr!("healthcheck-title"), rows))
}

pub fn activate(
    state: &mut AppState,
    focus: &mut ClientFocusManager,
) -> Option<AppAction> {
    let (context, row) = focus
        .with_picker(|picker| {
            selection(picker).map(|(context, row)| (context.clone(), row.clone()))
        })
        .flatten()?;
    focus.apply_client_focus_intent(tui_pages::FocusIntent::ClearOverlay);
    let path = format!("{}/{}", context.profile, row.table);
    if let Some(form) = state.form_state_for_path(&path) {
        form.active_filter = None;
    }
    crate::pages::forms::picker::set_pending_selection(state, path.clone(), row.id);
    Some(AppAction::Navigate(AppView::Form(path)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::kompress::exchange_rates::WaitingConversion;

    #[test]
    fn healthcheck_empty_says_everything_has_a_rate() {
        let picker = build("company", ListWaitingConversionsResponse::default()).unwrap();
        let Some(ClientPickerMode::Healthcheck(context)) = picker.mode_ref() else {
            panic!()
        };
        assert!(context.choices.is_empty());
        assert_eq!(picker.title, Some(crate::tr!("healthcheck-ready")));
    }

    #[test]
    fn healthcheck_filtered_selection_uses_record_identity() {
        let mut picker = build(
            "company",
            ListWaitingConversionsResponse {
                rows: vec![WaitingConversion {
                    table_name: "quotes".into(),
                    record_id: 42,
                    amount_column_name: "Price".into(),
                    reason: WaitingReason::Ready.into(),
                    ..Default::default()
                }],
                has_more: true,
            },
        ).unwrap();
        picker.input_mut().set_text("quotes");
        picker.refresh_filter();
        let (context, row) = selection(&picker).unwrap();
        assert_eq!(context.choices.len(), 1);
        assert_eq!(context.profile, "company");
        assert_eq!(row.id, 42);
        assert_eq!(row.reason, WaitingReason::Ready);
        assert_eq!(picker.title, Some(crate::tr!("healthcheck-cut-off")));
    }
}
