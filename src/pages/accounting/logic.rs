use super::{
    loader,
    model::{self, Period},
    picker, report,
    state::*,
};
use crate::{
    buffer::AppView,
    config::binds::Config,
    executor::action::AppAction,
    focus_manager::{ClientFocusManager, FocusManagerExt},
    navigation::{Page, Router},
    services::grpc_client::GrpcClient,
    state::app::state::AppState,
};
use anyhow::{Context, Result, bail, ensure};
use common::proto::kompress::accounting::*;
use jiff::Span;

pub fn context_profile(state: &AppState, router: &Router) -> Option<String> {
    match &router.current {
        Page::Accounting(profile) => Some(profile.clone()),
        Page::Preview(target) => Some(target.profile_name.clone()),
        Page::Form(path) => state
            .form_state_for_path_ref(path)
            .map(|form| form.profile_name.clone()),
        _ => state.selected_profile.clone(),
    }
}

pub fn handle(
    action: AccountingAction,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    router: &Router,
    orchestrator: &mut ClientFocusManager,
    config: &Config,
) -> Option<AppAction> {
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(run(
            action,
            state,
            grpc,
            router,
            orchestrator,
            config,
        ))
    });
    match result {
        Ok(action) => action,
        Err(error) => {
            state.interaction.command_message = format!("Accounting: {error:#}");
            None
        }
    }
}

pub fn focus(state: &AppState, profile: &str, orchestrator: &mut ClientFocusManager) {
    orchestrator.apply_client_focus_intent(crate::focus_manager::register_page(
        super::widgets::page_spec(state, profile),
    ));
}

fn clean(page: &AccountingPage) -> Result<()> {
    ensure!(!page.dirty(), "Save or revert the accounting draft first");
    Ok(())
}

fn selected(state: &AppState, profile: &str) -> Result<Period> {
    state
        .accounting
        .pages
        .get(profile)
        .and_then(AccountingPage::selected)
        .cloned()
        .context("Create or select a period first")
}

async fn require_manage(grpc: &GrpcClient) -> Result<()> {
    ensure!(
        loader::permissions(grpc).await?.permits(Access::Manage, ""),
        "Accounting management permission is required"
    );
    Ok(())
}

async fn run(
    action: AccountingAction,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    router: &Router,
    orchestrator: &mut ClientFocusManager,
    config: &Config,
) -> Result<Option<AppAction>> {
    let profile = match &action {
        AccountingAction::Open(Some(profile)) => profile.clone(),
        _ => context_profile(state, router)
            .context("Select a profile or use :accounting open PROFILE")?,
    };
    ensure!(!profile.trim().is_empty(), "Select a profile");
    ensure!(
        state.auth_state.auth_token.is_some(),
        "Sign in to open accounting"
    );
    if !state.accounting.pages.contains_key(&profile) {
        loader::refresh(grpc, state, &profile).await?;
    }
    if matches!(action, AccountingAction::Open(_))
        || (action == AccountingAction::Menu
            && !matches!(&router.current, Page::Accounting(current) if current == &profile))
    {
        if let Some(period) = state
            .accounting
            .pages
            .get(&profile)
            .and_then(AccountingPage::selected)
            .cloned()
        {
            let previous = loader::predecessor(grpc, state, &period).await?;
            let page = state.accounting.pages.get_mut(&profile).context("Accounting page was closed")?;
            page.predecessor = previous;
            if page.mode == FormMode::Period {
                page.show_period();
            }
        }
        return Ok(Some(AppAction::Navigate(AppView::Accounting {
            profile_name: profile,
        })));
    }
    if let Page::Preview(target) = &router.current {
        if action == AccountingAction::Refresh {
            state.preview.invalidate(Some(target.clone()));
            return Ok(None);
        }
    }
    ensure!(
        matches!(&router.current, Page::Accounting(current) if current == &profile),
        "Open the accounting period before running this action"
    );

    match action {
        AccountingAction::Menu => picker::show(
            orchestrator,
            picker::actions(&state.accounting.pages[&profile]),
        ),
        AccountingAction::Periods => {
            clean(&state.accounting.pages[&profile])?;
            loader::refresh(grpc, state, &profile).await?;
            picker::show(
                orchestrator,
                picker::periods(&state.accounting.pages[&profile]),
            );
        }
        AccountingAction::Previous | AccountingAction::Next => {
            clean(&state.accounting.pages[&profile])?;
            let page = state.accounting.pages.get_mut(&profile).context("Accounting page was closed")?;
            let current = page
                .periods
                .iter()
                .position(|period| Some(period.id) == page.selected_id)
                .unwrap_or(0);
            let next = if action == AccountingAction::Next {
                current.saturating_add(1)
            } else {
                current.saturating_sub(1)
            };
            if let Some(id) = page.periods.get(next).map(|period| period.id) {
                page.select(id);
            }
            if let Some(period) = state.accounting.pages[&profile].selected().cloned() {
                let previous = loader::predecessor(grpc, state, &period).await?;
                let page = state.accounting.pages.get_mut(&profile).context("Accounting page was closed")?;
                page.predecessor = previous;
                page.show_period();
            }
            focus(state, &profile, orchestrator);
        }
        AccountingAction::NewPeriod => {
            clean(&state.accounting.pages[&profile])?;
            require_manage(grpc).await?;
            loader::refresh(grpc, state, &profile).await?;
            let page = state.accounting.pages.get_mut(&profile).context("Accounting page was closed")?;
            ensure!(
                !page.approval.approved,
                "This profile is approved and final"
            );
            page.predecessor = page.periods.last().cloned();
            let start = page
                .predecessor
                .as_ref()
                .map(|period| period.end.checked_add(Span::new().days(1)))
                .transpose()?
                .map(|date| date.to_string())
                .unwrap_or_default();
            let previous = page
                .predecessor
                .as_ref()
                .map(Period::label)
                .unwrap_or_else(|| "None".to_string());
            page.set_form(
                FormMode::Create,
                vec![
                    Field::new(FieldKey::Kind, "Type", "month", true),
                    Field::new(FieldKey::Start, "Start", start, true),
                    Field::new(FieldKey::End, "End (partial only)", "", true),
                    Field::new(FieldKey::Previous, "Predecessor", previous, false),
                ],
            );
            state.interaction.command_message = "Choose month, year or partial; save creates the period. The picker selects a type or predecessor.".into();
            focus(state, &profile, orchestrator);
        }
        AccountingAction::Report(kind) => {
            let period = selected(state, &profile)?;
            let target = report::target(&profile, period.id, kind);
            state.preview.invalidate(Some(target.clone()));
            return Ok(Some(AppAction::Navigate(AppView::Preview { target })));
        }
        AccountingAction::Journals(filter) => {
            let period = selected(state, &profile)?;
            let rows = loader::journals(grpc, &profile).await?;
            let rows = rows
                .into_iter()
                .filter_map(|row| match loader::matches_journal(&row, &period, filter) {
                    Ok(true) => Some(Ok(row)),
                    Ok(false) => None,
                    Err(error) => Some(Err(error)),
                })
                .collect::<Result<Vec<_>>>()?;
            state.accounting.journal_previews.clear();
            picker::show(orchestrator, picker::journals(&profile, rows, filter));
        }
        AccountingAction::Close => {
            clean(&state.accounting.pages[&profile])?;
            review_close(grpc, state, &profile).await?;
            focus(state, &profile, orchestrator);
        }
        AccountingAction::Reopen => {
            clean(&state.accounting.pages[&profile])?;
            require_manage(grpc).await?;
            loader::refresh(grpc, state, &profile).await?;
            let page = &state.accounting.pages[&profile];
            let period = selected(state, &profile)?;
            model::check_reopen(&period, &page.periods, page.approval.approved)?;
            return Ok(Some(confirm(state, Mutation::Reopen { profile, period })));
        }
        AccountingAction::Approve => {
            clean(&state.accounting.pages[&profile])?;
            require_manage(grpc).await?;
            loader::refresh(grpc, state, &profile).await?;
            let page = &state.accounting.pages[&profile];
            ensure!(!page.approval.approved, "This profile is already approved");
            ensure!(
                !page.periods.is_empty() && page.periods.iter().all(|period| !period.is_open()),
                "Close every configured period before approval"
            );
            return Ok(Some(confirm(state, Mutation::Approve { profile })));
        }
        AccountingAction::PickField => {
            let data = picker::field(grpc, state, &profile).await?;
            picker::show(orchestrator, data);
        }
        AccountingAction::Revert => {
            state
                .accounting
                .pages
                .get_mut(&profile)
                .context("Accounting page was closed")?
                .show_period();
            state.accounting.pending = None;
            focus(state, &profile, orchestrator);
        }
        AccountingAction::Refresh => {
            let mode = state.accounting.pages[&profile].mode;
            if mode == FormMode::CloseReview {
                review_close(grpc, state, &profile).await?;
            } else {
                loader::refresh(grpc, state, &profile).await?;
            }
            invalidate(state, &profile);
            focus(state, &profile, orchestrator);
        }
        AccountingAction::Save => return save(grpc, state, &profile, orchestrator, config).await,
        AccountingAction::SaveAndQuit => {
            let mode = state.accounting.pages[&profile].mode;
            ensure!(
                mode != FormMode::CloseReview,
                "Confirm this accounting operation before quitting"
            );
            if mode != FormMode::Period {
                save(grpc, state, &profile, orchestrator, config).await?;
            }
            return Ok(Some(AppAction::ForceQuit));
        }
        AccountingAction::Open(_) => unreachable!(),
    }
    Ok(None)
}

pub async fn review_close(
    grpc: &mut GrpcClient,
    state: &mut AppState,
    profile: &str,
) -> Result<()> {
    if let Some(review) = state
        .accounting
        .pages
        .get_mut(profile)
        .and_then(|page| page.review.as_mut())
    {
        review.preview = None;
    }
    require_manage(grpc).await?;
    loader::refresh(grpc, state, profile).await?;
    let period = selected(state, profile)?;
    let previous = loader::predecessor(grpc, state, &period).await?;
    let mut blockers = Vec::new();
    if let Err(error) = model::check_close(
        &period,
        previous.as_ref(),
        state.accounting.pages[profile].approval.approved,
    ) {
        blockers.push(CloseBlocker { label: error.to_string(), inspect: None });
    }
    let journals = loader::journals(grpc, profile).await?;
    for row in journals {
        if loader::matches_journal(&row, &period, JournalFilter::Blocking)? {
            blockers.push(CloseBlocker {
                label: format!(
                    "Open journal {} #{} · {} to {} · {}",
                    row.journal_name, row.journal_id, row.period_start, row.period_end,
                    crate::pages::ledger::balance_label(&loader::balance(&row)?)
                ),
                inspect: Some(PickerChoice::Journal(row.journal_id)),
            });
        }
    }
    // Retrieve unresolved documents even when open journals already prevent close.
    let balances = grpc.list_period_balances(period.id, blockers.is_empty()).await?;
    blockers.extend(balances.waiting_records.iter().map(|row| waiting_blocker(profile, row)));
    let document = report::close_document(&period, &balances, &blockers)?;
    let page = state.accounting.pages.get_mut(profile).context("Accounting page was closed")?;
    page.mode = FormMode::CloseReview;
    page.review = Some(CloseReview {
        period,
        preview: blockers.is_empty().then_some(balances.revaluation_preview),
        blockers,
        document,
    });
    Ok(())
}

fn waiting_blocker(profile: &str, row: &common::proto::kompress::common::WaitingRecord) -> CloseBlocker {
    if row.record_id <= 0 || row.table_name.is_empty() {
        return CloseBlocker { label: row.reason.clone(), inspect: None };
    }
    let mut label = format!("{} #{}", row.table_name, row.record_id);
    for detail in [&row.column_name, &row.basis_date, &row.reason] {
        if !detail.is_empty() {
            label.push_str(" · ");
            label.push_str(detail);
        }
    }
    CloseBlocker {
        label,
        inspect: Some(PickerChoice::SourceRecord(profile.to_owned(), row.table_name.clone(), row.record_id)),
    }
}

async fn save(
    grpc: &mut GrpcClient,
    state: &mut AppState,
    profile: &str,
    orchestrator: &mut ClientFocusManager,
    _config: &Config,
) -> Result<Option<AppAction>> {
    let page = &state.accounting.pages[profile];
    let mode = page.mode;
    let form = page.editor.data_provider().clone();
    let previous = page.predecessor.clone();
    match mode {
        FormMode::Period => bail!("Periods are read-only; use the accounting actions"),
        FormMode::Create => {
            require_manage(grpc).await?;
            let kind = match form.value(FieldKey::Kind).trim().to_lowercase().as_str() {
                "month" => AccountingPeriodType::Month,
                "year" => AccountingPeriodType::Year,
                "partial" => AccountingPeriodType::Partial,
                _ => bail!("Period type must be month, year or partial"),
            };
            let request = model::create_request(
                profile,
                kind,
                form.value(FieldKey::Start).trim(),
                form.value(FieldKey::End).trim(),
                previous.as_ref(),
            )?;
            let created = Period::try_from(grpc.configure_accounting_period(request).await?)?;
            let page = state.accounting.pages.get_mut(profile).context("Accounting page was closed")?;
            page.periods.push(created.clone());
            page.periods.sort_by_key(|period| (period.start, period.id));
            page.select(created.id);
            state.interaction.command_message = format!("Created {}", created.label());
        }
        FormMode::CloseReview => {
            let review = page
                .review
                .as_ref()
                .context("Open the close review first")?;
            ensure!(
                review.blockers.is_empty(),
                "Inspect the unresolved records and journals in the accounting menu, then refresh"
            );
            let preview = review
                .preview
                .clone()
                .context("Refresh the close review before confirming")?;
            let period = review.period.clone();
            return Ok(Some(confirm(
                state,
                Mutation::Close {
                    profile: profile.into(),
                    period,
                    preview,
                },
            )));
        }
    }
    focus(state, profile, orchestrator);
    Ok(None)
}

pub fn confirm(state: &mut AppState, mutation: Mutation) -> AppAction {
    let (title, message, button) = match &mutation {
        Mutation::Close { period, .. } => (
            "Close period",
            format!(
                "{}\nPost the reviewed currency adjustments and freeze balances?",
                period.label()
            ),
            "Close period",
        ),
        Mutation::Reopen { period, .. } => (
            "Reopen period",
            format!(
                "{}\nFrozen balances will be invalidated and generated currency adjustments reversed.",
                period.label()
            ),
            "Reopen period",
        ),
        Mutation::Approve { profile } => (
            "Approve profile permanently",
            format!(
                "{profile}\nEvery period becomes final and cannot be reopened. This approval cannot be undone."
            ),
            "Approve profile",
        ),
    };
    state.accounting.pending = Some(mutation);
    AppAction::ShowDialog {
        title: title.into(),
        message,
        buttons: vec![crate::tr!("common-cancel"), button.into()],
        purpose: crate::ui::DialogPurpose::AccountingMutation,
    }
}

pub fn mutate(
    mutation: Mutation,
    state: &mut AppState,
    grpc: &mut GrpcClient,
    orchestrator: &mut ClientFocusManager,
    _config: &Config,
) -> Option<AppAction> {
    let profile = match &mutation {
        Mutation::Close { profile, .. }
        | Mutation::Reopen { profile, .. }
        | Mutation::Approve { profile } => profile.clone(),
    };
    let result = tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(async {
            let message = match &mutation {
                Mutation::Close {
                    period, preview, ..
                } => {
                    require_manage(grpc).await?;
                    let updated = Period::try_from(
                        grpc.close_accounting_period(period.id, preview.clone())
                            .await?,
                    )?;
                    update_period(state, updated);
                    format!("Closed {}", period.label())
                }
                Mutation::Reopen { period, .. } => {
                    require_manage(grpc).await?;
                    let updated =
                        Period::try_from(grpc.reopen_accounting_period(period.id).await?)?;
                    update_period(state, updated);
                    format!("Reopened {}", period.label())
                }
                Mutation::Approve { .. } => {
                    require_manage(grpc).await?;
                    let approval = grpc.approve_profile(profile.clone()).await?;
                    if let Some(page) = state.accounting.pages.get_mut(&profile) {
                        page.approval = approval;
                    }
                    format!("Approved {profile}")
                }
            };
            invalidate(state, &profile);
            if let Some(page) = state.accounting.pages.get_mut(&profile) {
                page.show_period();
            }
            state.interaction.command_message = message.clone();
            if let Err(error) = loader::refresh(grpc, state, &profile).await {
                state.interaction.command_message = format!("{message}; refresh failed: {error:#}");
            }
            focus(state, &profile, orchestrator);
            Ok::<_, anyhow::Error>(None)
        })
    });
    match result {
        Ok(action) => action,
        Err(error) => {
            if matches!(mutation, Mutation::Close { .. }) {
                if let Some(review) = state
                    .accounting
                    .pages
                    .get_mut(&profile)
                    .and_then(|page| page.review.as_mut())
                {
                    review.preview = None;
                }
            }
            state.interaction.command_message = format!("Accounting: {error:#}");
            None
        }
    }
}

pub fn invalidate(state: &mut AppState, profile: &str) {
    state.preview.invalidate_accounting();
    state
        .accounting
        .journal_previews
        .retain(|(owner, _), _| owner != profile);
}

fn update_period(state: &mut AppState, updated: Period) {
    for page in state.accounting.pages.values_mut() {
        if let Some(period) = page
            .periods
            .iter_mut()
            .find(|period| period.id == updated.id)
        {
            *period = updated.clone();
        }
        if page
            .predecessor
            .as_ref()
            .is_some_and(|period| period.id == updated.id)
        {
            page.predecessor = Some(updated.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_opens_the_waiting_document_and_keeps_restricted_records_anonymous() {
        use common::proto::kompress::common::WaitingRecord;
        let row = WaitingRecord {
            table_name: "Invoice".into(), record_id: i64::MAX, column_name: "Price".into(),
            basis_date: "2026-11-25".into(), reason: "Missing quote".into(),
        };
        let blocker = waiting_blocker("Company", &row);
        assert!(blocker.label.contains("2026-11-25"));
        assert_eq!(blocker.inspect, Some(PickerChoice::SourceRecord("Company".into(), "Invoice".into(), i64::MAX)));
        let blocked = waiting_blocker("Company", &WaitingRecord { reason: "Restricted".into(), ..Default::default() });
        assert_eq!(blocked.label, "Restricted");
        assert!(blocked.inspect.is_none());
    }

    #[test]
    fn confirmation_keeps_original_profile_period_and_exact_preview() {
        let (tx1, _) = tokio::sync::mpsc::channel(1);
        let mut state = AppState::new(
            tx1,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
        )
        .unwrap();
        let period = Period::try_from(AccountingPeriod {
            id: 7,
            profile_name: "company-a".into(),
            period_start: "2026-01-01".into(),
            period_end: "2026-01-31".into(),
            status: AccountingPeriodStatus::Open as i32,
            period_type: AccountingPeriodType::Month as i32,
            ..Default::default()
        })
        .unwrap();
        let raw = "[ { \"server_evidence\": 1, \"difference\": \"0.100\" } ]";
        let action = confirm(
            &mut state,
            Mutation::Close {
                profile: "company-a".into(),
                period,
                preview: raw.into(),
            },
        );
        state.selected_profile = Some("company-b".into());
        assert!(matches!(
            action,
            AppAction::ShowDialog {
                purpose: crate::ui::DialogPurpose::AccountingMutation,
                ..
            }
        ));
        let Mutation::Close {
            profile,
            period,
            preview,
        } = state.accounting.pending.take().unwrap()
        else {
            panic!("Expected a close request");
        };
        assert_eq!(profile, "company-a");
        assert_eq!(period.id, 7);
        assert_eq!(preview, raw);
    }
}
