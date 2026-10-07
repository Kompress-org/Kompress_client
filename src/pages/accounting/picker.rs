use super::{loader, logic, model::{self, Period}, report, state::*};
use crate::{buffer::AppView, executor::action::AppAction, focus_manager::{ClientFocusManager, FocusManagerExt},
    pages::preview::PreviewTarget, picker::{ClientPickerMode, PickerData, PickerEntry},
    services::grpc_client::GrpcClient, state::app::state::AppState};
use anyhow::{Context, Result, bail, ensure};
use common::proto::komp_ac::accounting::{CarryForwardValueKind, JournalSummary, ListCarryForwardResponse};
use tui_pages::canvas::DataProvider;

pub fn show(focus: &mut ClientFocusManager, picker: PickerData) {
    focus.apply_client_focus_intent(crate::focus_manager::show_picker(picker));
}

fn build(profile: &str, title: &str, rows: Vec<(String, Vec<String>, PickerChoice)>, predecessors: Vec<Period>, preview: bool) -> PickerData {
    let (entries, choices): (Vec<_>, Vec<_>) = rows.into_iter().map(|(label, preview, choice)| (PickerEntry::new(label, preview), choice)).unzip();
    let mut picker = PickerData::with_entries(entries);
    if !preview { picker = picker.single_pane(); }
    picker.title = Some(format!("{profile} / {title}"));
    picker.query_placeholder = "Search".into();
    picker.set_mode(ClientPickerMode::Accounting(AccountingPicker { profile: profile.into(), choices, predecessors }));
    picker
}

pub fn is_accounting(picker: &PickerData) -> bool { matches!(picker.mode_ref(), Some(ClientPickerMode::Accounting(_))) }

fn selection(picker: &PickerData) -> Option<(AccountingPicker, PickerChoice)> {
    let ClientPickerMode::Accounting(context) = picker.mode_ref()? else { return None; };
    let choice = context.choices.get(picker.rows.selected_source_index()?)?.clone();
    Some((context.clone(), choice))
}

pub fn journal_target(picker: &PickerData) -> Option<(String, i64)> {
    let (context, PickerChoice::Journal(id)) = selection(picker)? else { return None; };
    Some((context.profile, id))
}

pub fn actions(page: &AccountingPage) -> PickerData {
    let mut rows = vec![
        ("Select period", AccountingAction::Periods),
        ("Journals", AccountingAction::Journals(JournalFilter::Period)),
        ("Unbalanced journals", AccountingAction::Journals(JournalFilter::Unbalanced)),
        ("Journals blocking close", AccountingAction::Journals(JournalFilter::Blocking)),
        ("Trial balance", AccountingAction::Report(ReportKind::Trial)),
        ("Book balances", AccountingAction::Report(ReportKind::Book)),
        ("Denomination balances", AccountingAction::Report(ReportKind::Denomination)),
        ("Opening balances", AccountingAction::Report(ReportKind::Opening)),
        ("Carry-forward rules", AccountingAction::Mappings),
        ("Refresh", AccountingAction::Refresh),
    ];
    if page.permissions.permits(Access::Manage, &page.profile) && !page.approval.approved {
        rows.extend([
            ("New period", AccountingAction::NewPeriod),
            ("New carry-forward rule", AccountingAction::NewMapping),
            ("Remove carry-forward rule", AccountingAction::RemoveMapping),
            ("Review close", AccountingAction::Close),
            ("Reopen period", AccountingAction::Reopen),
            ("Approve profile permanently", AccountingAction::Approve),
        ]);
    }
    if page.mode != FormMode::Period {
        rows.push(("Save / confirm", AccountingAction::Save));
        rows.push(("Revert / return to period", AccountingAction::Revert));
    }
    build(&page.profile, "accounting actions", rows.into_iter().map(|(label, action)| (label.into(), vec![], PickerChoice::Action(action))).collect(), vec![], false)
}

pub fn periods(page: &AccountingPage) -> PickerData {
    let rows = page.periods.iter().rev().map(|period| {
        let status = if page.approval.approved { "Final" } else if period.is_open() { "Open" } else { "Closed" };
        (format!("{} · {status}", period.label()), vec![], PickerChoice::Period(period.id))
    }).collect();
    build(&page.profile, "periods", rows, vec![], false)
}

pub fn journals(profile: &str, rows: Vec<JournalSummary>, filter: JournalFilter) -> PickerData {
    let title = match filter { JournalFilter::Period => "journals", JournalFilter::Unbalanced => "unbalanced journals", JournalFilter::Blocking => "journals blocking close" };
    let rows = rows.into_iter().map(|row| (
        format!("{} · {} · {} {} · {}", format!("{} – {}", row.period_start, row.period_end), row.journal_name, row.balance, row.currency, if row.closed { "Closed" } else { "Open" }),
        vec![row.description], PickerChoice::Journal(row.journal_id),
    )).collect();
    build(profile, title, rows, vec![], true)
}

pub fn mappings(profile: &str, opening: ListCarryForwardResponse, remove: bool) -> Result<PickerData> {
    let status = report::opening_status(opening.status)?;
    let mut rows = Vec::new();
    for line in opening.lines {
        let value = report::carry_value(&line, &opening.source_profile_name)?;
        let mut details = vec![format!("Value: {value}"), format!("Target: {profile}/{}", line.target_account), format!("Amount: {} {}", line.amount, line.currency)];
        if !line.quantity.is_empty() { details.push(format!("Quantity: {} {}", line.quantity, line.denomination_currency)); }
        details.extend(line.inputs.iter().map(|input| format!("From {}: {} {}", input.account, input.balance, line.currency)));
        let choice = if remove { PickerChoice::Unmap(line.rule_id, line.target_account.clone()) } else {
            let kind = match CarryForwardValueKind::try_from(line.kind)? {
                CarryForwardValueKind::Manual => "manual", CarryForwardValueKind::Result => "result", _ => "balance",
            };
            let classes = line.result_classes.iter().map(|class| model::statement_class_code(*class)).collect::<Result<Vec<_>>>()?.join(",");
            PickerChoice::Rule(RuleDraft { kind, source: line.source_account, classes, accounts: line.result_accounts.join(","),
                amount: line.manual_amount, quantity: line.manual_quantity, target: line.target_account.clone() })
        };
        rows.push((format!("{value} → {} · {} {} · {status}", line.target_account, line.amount, line.currency), details, choice));
    }
    Ok(build(profile, if remove { "remove carry-forward rule" } else { "carry-forward rules" }, rows, vec![], true))
}

pub async fn field(grpc: &mut GrpcClient, state: &AppState, profile: &str) -> Result<PickerData> {
    let page = &state.accounting.pages[profile];
    let key = page.editor.data_provider().fields.get(page.editor.current_field()).context("Select a field")?.key;
    let values = match key {
        FieldKey::Kind if page.mode == FormMode::Create => vec!["month".into(), "year".into(), "partial".into()],
        FieldKey::Previous if page.mode == FormMode::Create => {
            ensure!(page.periods.is_empty(), "Subsequent periods must follow the latest period in this profile");
            let predecessors = loader::predecessor_candidates(grpc, state, profile).await?;
            let mut rows = vec![("None".into(), vec![], PickerChoice::Predecessor(None))];
            rows.extend(predecessors.iter().map(|period| (period.label(), vec![], PickerChoice::Predecessor(Some(period.id)))));
            return Ok(build(profile, "predecessor", rows, predecessors, false));
        }
        FieldKey::ValueKind if page.mode == FormMode::Mapping => vec!["balance".into(), "result".into(), "manual".into()],
        FieldKey::SourceAccount if page.mode == FormMode::Mapping => {
            let previous = page.predecessor.as_ref().context("Predecessor is unavailable")?;
            loader::accounts(grpc, &previous.profile).await?
        }
        FieldKey::TargetAccount if page.mode == FormMode::Mapping => loader::accounts(grpc, profile).await?,
        _ => bail!("This field has no picker; enter dates as YYYY-MM-DD"),
    };
    Ok(build(profile, "select value", values.into_iter().map(|value| (value.clone(), vec![], PickerChoice::Field(key, value))).collect(), vec![], false))
}

pub fn activate(state: &mut AppState, grpc: &mut GrpcClient, focus: &mut ClientFocusManager, router: &crate::navigation::Router) -> Option<AppAction> {
    let (context, choice) = focus.with_picker(selection).flatten()?;
    focus.apply_client_focus_intent(tui_pages::FocusIntent::ClearOverlay);
    let result = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(async {
        if !matches!(&choice, PickerChoice::Journal(_) | PickerChoice::SourceRecord(..)) {
            ensure!(matches!(&router.current, crate::navigation::Page::Accounting(profile) if profile == &context.profile), "Return to the accounting profile before using this selection");
        }
        match choice {
            PickerChoice::Action(action) => return Ok(Some(AppAction::Accounting(action))),
            PickerChoice::Journal(id) => return Ok(Some(AppAction::Navigate(AppView::Preview { target: crate::pages::ledger::preview::target(&context.profile, id) }))),
            PickerChoice::SourceRecord(profile, table, id) => {
                let path = format!("{profile}/{table}");
                if let Some(form) = state.form_state_for_path(&path) { form.active_filter = None; }
                crate::pages::forms::picker::set_pending_selection(state, path.clone(), id);
                return Ok(Some(AppAction::Navigate(AppView::Form(path))));
            }
            PickerChoice::Period(id) => {
                let page = state.accounting.pages.get_mut(&context.profile).context("Accounting page was closed")?;
                ensure!(!page.dirty(), "Save or revert the draft first");
                ensure!(page.select(id), "Period no longer exists; refresh the list");
                let period = page.selected().cloned().unwrap();
                let previous = loader::predecessor(grpc, state, &period).await?;
                let page = state.accounting.pages.get_mut(&context.profile).unwrap();
                page.predecessor = previous;
                page.show_period();
            }
            PickerChoice::Predecessor(id) => {
                let page = state.accounting.pages.get_mut(&context.profile).context("Accounting page was closed")?;
                ensure!(page.mode == FormMode::Create && page.periods.is_empty(), "Predecessor selection is no longer available");
                page.predecessor = id.and_then(|id| context.predecessors.iter().find(|period| period.id == id).cloned());
                let mut fields = page.editor.data_provider().fields.clone();
                let field = fields.iter_mut().find(|field| field.key == FieldKey::Previous).unwrap();
                field.value = page.predecessor.as_ref().map(Period::label).unwrap_or_else(|| "None".into());
                let baseline = page.baseline.clone();
                page.set_form(FormMode::Create, fields);
                page.baseline = baseline;
            }
            PickerChoice::Field(key, value) => {
                let page = state.accounting.pages.get_mut(&context.profile).context("Accounting page was closed")?;
                let index = page.editor.data_provider().fields.iter().position(|field| field.key == key && field.editable).context("Field is no longer editable")?;
                page.editor.data_provider_mut().set_field_value(index, value);
            }
            PickerChoice::Rule(draft) => {
                let page = &state.accounting.pages[&context.profile];
                ensure!(!page.dirty(), "Save or revert the draft first");
                ensure!(page.permissions.permits(Access::Manage, &context.profile), "Accounting management permission is required");
                let period = page.selected().cloned().context("Select a period")?;
                ensure!(period.is_open(), "Carry-forward rules can only change in open periods");
                let previous = loader::predecessor(grpc, state, &period).await?;
                let page = state.accounting.pages.get_mut(&context.profile).unwrap();
                page.predecessor = previous;
                page.set_form(FormMode::Mapping, logic::rule_fields(draft));
            }
            PickerChoice::Unmap(rule_id, target) => {
                let page = &state.accounting.pages[&context.profile];
                ensure!(!page.dirty(), "Save or revert the draft first");
                let period = page.selected().context("Select a period")?;
                ensure!(period.is_open(), "Carry-forward rules can only change in open periods");
                let period_id = period.id;
                return Ok(Some(logic::confirm(state, Mutation::Unmap { profile: context.profile.clone(), period_id, rule_id, target })));
            }
        }
        logic::focus(state, &context.profile, focus);
        Ok::<_, anyhow::Error>(None)
    }));
    match result {
        Ok(action) => action,
        Err(error) => { state.interaction.command_message = format!("Accounting: {error:#}"); None }
    }
}

pub async fn load_preview(state: &mut AppState, grpc: &mut GrpcClient, focus: &ClientFocusManager) -> bool {
    let Some(target) = focus.with_picker(journal_target).flatten() else { return false; };
    if state.accounting.journal_previews.contains_key(&target) { return false; }
    let journal = grpc.get_journal(target.0.clone(), target.1).await.map_err(|error| format!("{error:#}"));
    state.accounting.journal_previews.insert(target, journal);
    true
}

pub fn open_ledger_sources(state: &mut AppState, grpc: &mut GrpcClient, focus: &mut ClientFocusManager, target: &PreviewTarget) -> Option<AppAction> {
    if target.kind != crate::pages::ledger::preview::LEDGER_PREVIEW_KIND { return None; }
    let result = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(async {
        let journal = grpc.get_journal(target.profile_name.clone(), target.resource_id.parse()?).await?;
        let mut sources = std::collections::BTreeSet::new();
        for line in journal.lines {
            if !line.source_table_name.is_empty() && line.source_record_id > 0 {
                sources.insert((line.source_table_name, line.source_record_id));
            }
        }
        ensure!(!sources.is_empty(), "This journal has no source records");
        let rows = sources.into_iter().map(|(table, id)| (format!("{table} / #{id}"), vec![], PickerChoice::SourceRecord(target.profile_name.clone(), table, id))).collect();
        show(focus, build(&target.profile_name, "journal source records", rows, vec![], false));
        Ok::<_, anyhow::Error>(())
    }));
    if let Err(error) = result { state.interaction.command_message = format!("Ledger: {error:#}"); }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtered_picker_keeps_profile_and_original_resource_id() {
        let mut picker = build("company-a", "periods", vec![
            ("January".into(), vec![], PickerChoice::Period(17)),
            ("February".into(), vec![], PickerChoice::Period(29)),
        ], vec![], false);
        picker.input_mut().set_text("February");
        picker.refresh_filter();
        let (context, choice) = selection(&picker).unwrap();
        assert_eq!(context.profile, "company-a");
        assert_eq!(choice, PickerChoice::Period(29));
    }
}
