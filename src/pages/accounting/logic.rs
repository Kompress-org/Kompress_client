use super::{loader, model::{self, Period}, picker, report, state::*};
use crate::{buffer::AppView, config::binds::Config, executor::action::AppAction,
    focus_manager::{ClientFocusManager, FocusManagerExt}, navigation::{Page, Router},
    services::grpc_client::GrpcClient, state::app::state::AppState};
use anyhow::{Context, Result, bail, ensure};
use common::proto::komp_ac::{accounting::*, search2::{ColumnFilter, FilterType, Search2Request}};
use jiff::Span;

pub fn context_profile(state: &AppState, router: &Router) -> Option<String> {
    match &router.current {
        Page::Accounting(profile) => Some(profile.clone()),
        Page::Preview(target) => Some(target.profile_name.clone()),
        Page::Form(path) => state.form_state_for_path_ref(path).map(|form| form.profile_name.clone()),
        _ => state.selected_profile.clone(),
    }
}

pub fn handle(action: AccountingAction, state: &mut AppState, grpc: &mut GrpcClient, router: &Router,
    orchestrator: &mut ClientFocusManager, config: &Config) -> Option<AppAction> {
    let result = tokio::task::block_in_place(|| tokio::runtime::Handle::current()
        .block_on(run(action, state, grpc, router, orchestrator, config)));
    match result {
        Ok(action) => action,
        Err(error) => { state.interaction.command_message = format!("Accounting: {error:#}"); None }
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
    state.accounting.pages.get(profile).and_then(AccountingPage::selected).cloned().context("Create or select a period first")
}

async fn require_manage(grpc: &GrpcClient) -> Result<()> {
    ensure!(loader::permissions(grpc).await?.permits(Access::Manage, "", ""), "Accounting management permission is required");
    Ok(())
}

async fn run(action: AccountingAction, state: &mut AppState, grpc: &mut GrpcClient, router: &Router,
    orchestrator: &mut ClientFocusManager, config: &Config) -> Result<Option<AppAction>> {
    let profile = match &action {
        AccountingAction::Open(Some(profile)) => profile.clone(),
        _ => context_profile(state, router).context("Select a profile or use :accounting open PROFILE")?,
    };
    ensure!(!profile.trim().is_empty(), "Select a profile");
    ensure!(state.auth_state.auth_token.is_some(), "Sign in to open accounting");
    if !state.accounting.pages.contains_key(&profile) { loader::refresh(grpc, state, &profile).await?; }
    if matches!(action, AccountingAction::Open(_))
        || (action == AccountingAction::Menu && !matches!(&router.current, Page::Accounting(current) if current == &profile))
    {
        if let Some(period) = state.accounting.pages.get(&profile).and_then(AccountingPage::selected).cloned() {
            let previous = loader::predecessor(grpc, state, &period).await?;
            let page = state.accounting.pages.get_mut(&profile).unwrap();
            page.predecessor = previous;
            if page.mode == FormMode::Period { page.show_period(); }
        }
        return Ok(Some(AppAction::Navigate(AppView::Accounting { profile_name: profile })));
    }
    if let Page::Preview(target) = &router.current {
        if action == AccountingAction::Refresh {
            state.preview.invalidate(Some(target.clone()));
            return Ok(None);
        }
    }
    ensure!(matches!(&router.current, Page::Accounting(current) if current == &profile), "Open the accounting period before running this action");

    match action {
        AccountingAction::Menu => picker::show(orchestrator, picker::actions(&state.accounting.pages[&profile])),
        AccountingAction::Periods => {
            clean(&state.accounting.pages[&profile])?;
            loader::refresh(grpc, state, &profile).await?;
            picker::show(orchestrator, picker::periods(&state.accounting.pages[&profile]));
        }
        AccountingAction::Previous | AccountingAction::Next => {
            clean(&state.accounting.pages[&profile])?;
            let page = state.accounting.pages.get_mut(&profile).unwrap();
            let current = page.periods.iter().position(|period| Some(period.id) == page.selected_id).unwrap_or(0);
            let next = if action == AccountingAction::Next { current.saturating_add(1) } else { current.saturating_sub(1) };
            if let Some(id) = page.periods.get(next).map(|period| period.id) { page.select(id); }
            if let Some(period) = state.accounting.pages[&profile].selected().cloned() {
                let previous = loader::predecessor(grpc, state, &period).await?;
                let page = state.accounting.pages.get_mut(&profile).unwrap();
                page.predecessor = previous;
                page.show_period();
            }
            focus(state, &profile, orchestrator);
        }
        AccountingAction::NewPeriod => {
            clean(&state.accounting.pages[&profile])?;
            require_manage(grpc).await?;
            loader::refresh(grpc, state, &profile).await?;
            let page = state.accounting.pages.get_mut(&profile).unwrap();
            ensure!(!page.approval.approved, "This profile is approved and final");
            page.predecessor = page.periods.last().cloned();
            let start = page.predecessor.as_ref().map(|period| period.end.checked_add(Span::new().days(1))).transpose()?.map(|date| date.to_string()).unwrap_or_default();
            let previous = page.predecessor.as_ref().map(Period::label).unwrap_or_else(|| "None".to_string());
            page.set_form(FormMode::Create, vec![
                Field::new(FieldKey::Kind, "Type", "month", true),
                Field::new(FieldKey::Start, "Start", start, true),
                Field::new(FieldKey::End, "End (partial only)", "", true),
                Field::new(FieldKey::Previous, "Predecessor", previous, false),
            ]);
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
            let rows = rows.into_iter().filter_map(|row| match loader::matches_journal(&row, &period, filter) {
                Ok(true) => Some(Ok(row)), Ok(false) => None, Err(error) => Some(Err(error)),
            }).collect::<Result<Vec<_>>>()?;
            state.accounting.journal_previews.clear();
            picker::show(orchestrator, picker::journals(&profile, rows, filter));
        }
        AccountingAction::Mappings | AccountingAction::RemoveMapping => {
            let period = selected(state, &profile)?;
            let opening = grpc.list_carry_forward(period.id).await?;
            picker::show(orchestrator, picker::mappings(&profile, opening, action == AccountingAction::RemoveMapping)?);
        }
        AccountingAction::NewMapping => {
            clean(&state.accounting.pages[&profile])?;
            require_manage(grpc).await?;
            let period = selected(state, &profile)?;
            ensure!(period.is_open() && period.previous_id.is_some(), "Carry-forward rules require an open year with a predecessor");
            let previous = loader::predecessor(grpc, state, &period).await?;
            let page = state.accounting.pages.get_mut(&profile).unwrap();
            page.predecessor = previous;
            let mut fields = vec![
                Field::new(FieldKey::SourcePeriod, "Source period", page.predecessor.as_ref().map(Period::label).unwrap_or_default(), false),
                Field::new(FieldKey::TargetPeriod, "Target period", period.label(), false),
            ];
            fields.extend(rule_fields(RuleDraft { kind: "balance", source: String::new(), amount: String::new(), quantity: String::new(), target: String::new() }));
            page.set_form(FormMode::Mapping, fields);
            state.interaction.command_message = "Value is balance (source account) or manual (amount, quantity for foreign targets); save creates the rule.".into();
            focus(state, &profile, orchestrator);
        }
        AccountingAction::Transfer => {
            clean(&state.accounting.pages[&profile])?;
            let period = selected(state, &profile)?;
            ensure!(period.is_open(), "Transfer target period must be open");
            let previous = loader::predecessor(grpc, state, &period).await?.context("A transfer requires a predecessor")?;
            ensure!(!previous.is_open(), "Close the source period before generating a transfer");
            let tables = loader::transfer_tables(grpc, &profile).await?;
            ensure!(!tables.is_empty(), "Create a table with an accounting_transfer column in this profile first");
            let page = state.accounting.pages.get_mut(&profile).unwrap();
            page.predecessor = Some(previous.clone());
            page.transfer_tables = tables;
            page.set_form(FormMode::Transfer, vec![
                Field::new(FieldKey::SourcePeriod, "Source period", previous.label(), false),
                Field::new(FieldKey::TargetPeriod, "Target period", period.label(), false),
                Field::new(FieldKey::Table, "Table", page.transfer_tables[0].clone(), true),
            ]);
            state.interaction.command_message = "Choose the transfer table; save reviews generation.".into();
            focus(state, &profile, orchestrator);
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
            ensure!(!page.periods.is_empty() && page.periods.iter().all(|period| !period.is_open()), "Close every configured period before approval");
            return Ok(Some(confirm(state, Mutation::Approve { profile })));
        }
        AccountingAction::PickField => {
            let data = picker::field(grpc, state, &profile).await?;
            picker::show(orchestrator, data);
        }
        AccountingAction::Revert => {
            state.accounting.pages.get_mut(&profile).unwrap().show_period();
            state.accounting.pending = None;
            focus(state, &profile, orchestrator);
        }
        AccountingAction::Refresh => {
            let mode = state.accounting.pages[&profile].mode;
            if mode == FormMode::CloseReview { review_close(grpc, state, &profile).await?; }
            else { loader::refresh(grpc, state, &profile).await?; }
            invalidate(state, &profile);
            focus(state, &profile, orchestrator);
        }
        AccountingAction::Save => return save(grpc, state, &profile, orchestrator, config).await,
        AccountingAction::SaveAndQuit => {
            let mode = state.accounting.pages[&profile].mode;
            ensure!(!matches!(mode, FormMode::Transfer | FormMode::CloseReview), "Confirm this accounting operation before quitting");
            if mode != FormMode::Period { save(grpc, state, &profile, orchestrator, config).await?; }
            return Ok(Some(AppAction::ForceQuit));
        }
        AccountingAction::Open(_) => unreachable!(),
    }
    Ok(None)
}

pub async fn review_close(grpc: &mut GrpcClient, state: &mut AppState, profile: &str) -> Result<()> {
    if let Some(review) = state.accounting.pages.get_mut(profile).and_then(|page| page.review.as_mut()) { review.preview = None; }
    require_manage(grpc).await?;
    loader::refresh(grpc, state, profile).await?;
    let period = selected(state, profile)?;
    let previous = loader::predecessor(grpc, state, &period).await?;
    let mut blockers = Vec::new();
    if let Err(error) = model::check_close(&period, previous.as_ref(), state.accounting.pages[profile].approval.approved) {
        blockers.push(error.to_string());
    }
    let journals = loader::journals(grpc, profile).await?;
    for row in journals {
        if loader::matches_journal(&row, &period, JournalFilter::Blocking)? {
            blockers.push(format!("Open journal {} · {} · balance {} {}", row.journal_name, format!("{} – {}", row.period_start, row.period_end), row.balance, row.currency));
        }
    }
    let balances = if blockers.is_empty() { grpc.list_period_balances(period.id, true).await? }
        else { ListPeriodBalancesResponse { revaluation_preview: "[]".into(), ..Default::default() } };
    let document = report::close_document(&period, &balances, &blockers)?;
    let page = state.accounting.pages.get_mut(profile).unwrap();
    page.mode = FormMode::CloseReview;
    page.review = Some(CloseReview { period, preview: blockers.is_empty().then_some(balances.revaluation_preview), blockers, document });
    Ok(())
}

async fn save(grpc: &mut GrpcClient, state: &mut AppState, profile: &str, orchestrator: &mut ClientFocusManager, _config: &Config) -> Result<Option<AppAction>> {
    let page = &state.accounting.pages[profile];
    let mode = page.mode;
    let form = page.editor.data_provider().clone();
    let previous = page.predecessor.clone();
    match mode {
        FormMode::Period => bail!("Periods are read-only; use the accounting actions"),
        FormMode::Create => {
            require_manage(grpc).await?;
            let kind = match form.value(FieldKey::Kind).trim().to_lowercase().as_str() {
                "month" => AccountingPeriodType::Month, "year" => AccountingPeriodType::Year, "partial" => AccountingPeriodType::Partial,
                _ => bail!("Period type must be month, year or partial"),
            };
            let request = model::create_request(profile, kind, form.value(FieldKey::Start).trim(), form.value(FieldKey::End).trim(), previous.as_ref())?;
            let created = Period::try_from(grpc.configure_accounting_period(request).await?)?;
            let page = state.accounting.pages.get_mut(profile).unwrap();
            page.periods.push(created.clone());
            page.periods.sort_by_key(|period| (period.start, period.id));
            page.select(created.id);
            state.interaction.command_message = format!("Created {}", created.label());
        }
        FormMode::Mapping => {
            require_manage(grpc).await?;
            let period = selected(state, profile)?;
            ensure!(period.is_open() && period.previous_id.is_some(), "Carry-forward rules require an open year with a predecessor");
            let kind = match form.value(FieldKey::ValueKind).trim().to_lowercase().as_str() {
                "balance" => CarryForwardValueKind::Balance, "manual" => CarryForwardValueKind::Manual,
                _ => bail!("Value must be balance or manual"),
            };
            let balance = kind == CarryForwardValueKind::Balance;
            let source = if balance { form.value(FieldKey::SourceAccount).trim() } else { "" };
            let amount = if balance { "" } else { form.value(FieldKey::ManualAmount).trim() };
            let quantity = if balance { "" } else { form.value(FieldKey::ManualQuantity).trim() };
            let target = form.value(FieldKey::TargetAccount).trim();
            ensure!(!target.is_empty(), "Choose a target account");
            ensure!(if balance { !source.is_empty() } else { !amount.is_empty() }, "A balance value needs a source account; a manual value needs an amount");
            let line = grpc.save_carry_forward_rule(SaveCarryForwardRuleRequest {
                target_period_id: period.id, kind: kind.into(), source_account: source.into(),
                manual_amount: amount.into(), manual_quantity: quantity.into(), target_account: target.into(),
            }).await?;
            state.accounting.pages.get_mut(profile).unwrap().show_period();
            invalidate(state, profile);
            state.interaction.command_message = format!("Carried {} {} → {target}", line.amount, line.currency);
        }
        FormMode::Transfer => {
            let target = selected(state, profile)?;
            let source = previous.context("Select a predecessor")?;
            let table = form.value(FieldKey::Table).trim().to_string();
            ensure!(target.is_open() && !source.is_open() && target.previous_id == Some(source.id), "Transfer requires the selected open period and its closed predecessor");
            ensure!(loader::transfer_tables(grpc, profile).await?.contains(&table), "Select an accounting transfer table from this profile");
            let access = loader::permissions(grpc).await?;
            ensure!(access.permits(Access::InsertTable, profile, &table), "No insert permission for this transfer table");
            if access.permits(Access::ReadTable, profile, &table) {
                let existing = grpc.search_table(Search2Request {
                    profile_name: profile.into(), table_name: table.clone(), limit: Some(1),
                    column_filters: vec![ColumnFilter { column_name: "target_period_id".into(), filter_type: FilterType::Equals as i32, value: target.id.to_string(), value2: None }],
                    ..Default::default()
                }).await?;
                ensure!(existing.total_count == 0, "Transfers already exist for this table and target period; open the table to inspect them");
            }
            return Ok(Some(confirm(state, Mutation::Transfer { profile: profile.into(), table, source, target })));
        }
        FormMode::CloseReview => {
            let review = page.review.as_ref().context("Open the close review first")?;
            ensure!(review.blockers.is_empty(), "Resolve the open journals or period blockers before closing");
            let preview = review.preview.clone().context("Refresh the close review before confirming")?;
            let period = review.period.clone();
            return Ok(Some(confirm(state, Mutation::Close { profile: profile.into(), period, preview })));
        }
    }
    focus(state, profile, orchestrator);
    Ok(None)
}

/// Editable fields of a carry-forward rule form.
pub fn rule_fields(draft: RuleDraft) -> Vec<Field> {
    vec![
        Field::new(FieldKey::ValueKind, "Value (balance/manual)", draft.kind, true),
        Field::new(FieldKey::SourceAccount, "Source account", draft.source, true),
        Field::new(FieldKey::ManualAmount, "Manual amount", draft.amount, true),
        Field::new(FieldKey::ManualQuantity, "Manual quantity", draft.quantity, true),
        Field::new(FieldKey::TargetAccount, "Target account", draft.target, true),
    ]
}

pub fn confirm(state: &mut AppState, mutation: Mutation) -> AppAction {
    let (title, message, button) = match &mutation {
        Mutation::Close { period, .. } => ("Close period", format!("{}\nPost the reviewed currency adjustments and freeze balances?", period.label()), "Close period"),
        Mutation::Reopen { period, .. } => ("Reopen period", format!("{}\nFrozen balances will be invalidated and generated currency adjustments reversed.", period.label()), "Reopen period"),
        Mutation::Approve { profile } => ("Approve profile permanently", format!("{profile}\nEvery period becomes final and cannot be reopened. This approval cannot be undone."), "Approve profile"),
        Mutation::Unmap { profile, target, .. } => ("Remove carry-forward rule", format!("{profile} / {target}\nRemove this carry-forward rule?"), "Remove rule"),
        Mutation::Transfer { table, source, target, .. } => ("Generate accounting transfer", format!("From: {}\nTo: {}\nTable: {table}\nGenerate transfer records?", source.label(), target.label()), "Generate"),
    };
    state.accounting.pending = Some(mutation);
    AppAction::ShowDialog { title: title.into(), message, buttons: vec![crate::tr!("common-cancel"), button.into()], purpose: crate::ui::DialogPurpose::AccountingMutation }
}

pub fn mutate(mutation: Mutation, state: &mut AppState, grpc: &mut GrpcClient, orchestrator: &mut ClientFocusManager, config: &Config) -> Option<AppAction> {
    let profile = match &mutation {
        Mutation::Close { profile, .. } | Mutation::Reopen { profile, .. } | Mutation::Approve { profile } | Mutation::Unmap { profile, .. } | Mutation::Transfer { profile, .. } => profile.clone(),
    };
    let result = tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(async {
        let mut open_table = None;
        let message = match &mutation {
            Mutation::Close { period, preview, .. } => {
                require_manage(grpc).await?;
                let updated = Period::try_from(grpc.close_accounting_period(period.id, preview.clone()).await?)?;
                update_period(state, updated);
                format!("Closed {}", period.label())
            }
            Mutation::Reopen { period, .. } => {
                require_manage(grpc).await?;
                let updated = Period::try_from(grpc.reopen_accounting_period(period.id).await?)?;
                update_period(state, updated);
                format!("Reopened {}", period.label())
            }
            Mutation::Approve { .. } => {
                require_manage(grpc).await?;
                let approval = grpc.approve_profile(profile.clone()).await?;
                if let Some(page) = state.accounting.pages.get_mut(&profile) { page.approval = approval; }
                format!("Approved {profile}")
            }
            Mutation::Unmap { period_id, rule_id, target, .. } => {
                require_manage(grpc).await?;
                grpc.delete_carry_forward_rule(DeleteCarryForwardRuleRequest { target_period_id: *period_id, rule_id: *rule_id }).await?;
                format!("Removed carry-forward rule into {target}")
            }
            Mutation::Transfer { table, source, target, .. } => {
                let result = grpc.generate_accounting_transfer(GenerateAccountingTransferRequest {
                    profile_name: profile.clone(), table_name: table.clone(), source_period_id: source.id, target_period_id: target.id,
                }).await?;
                open_table = Some((table.clone(), target.id));
                format!("Generated {} records in {profile}/{table}", result.generated_row_count)
            }
        };
        invalidate(state, &profile);
        if let Some(page) = state.accounting.pages.get_mut(&profile) { page.show_period(); }
        state.interaction.command_message = message.clone();
        if let Err(error) = loader::refresh(grpc, state, &profile).await {
            state.interaction.command_message = format!("{message}; refresh failed: {error:#}");
        }
        focus(state, &profile, orchestrator);
        if let Some((table, period_id)) = open_table {
            match open_transfer_rows(grpc, state, config, orchestrator, &profile, &table, period_id).await {
                Ok(action) => return Ok(Some(action)),
                Err(error) => state.interaction.command_message = format!("{message}; could not open records: {error:#}"),
            }
        }
        Ok::<_, anyhow::Error>(None)
    }));
    match result {
        Ok(action) => action,
        Err(error) => {
            if matches!(mutation, Mutation::Close { .. }) {
                if let Some(review) = state.accounting.pages.get_mut(&profile).and_then(|page| page.review.as_mut()) { review.preview = None; }
            }
            state.interaction.command_message = format!("Accounting: {error:#}");
            None
        }
    }
}

pub fn invalidate(state: &mut AppState, profile: &str) {
    state.preview.invalidate_accounting();
    state.accounting.journal_previews.retain(|(owner, _), _| owner != profile);
}

fn update_period(state: &mut AppState, updated: Period) {
    for page in state.accounting.pages.values_mut() {
        if let Some(period) = page.periods.iter_mut().find(|period| period.id == updated.id) { *period = updated.clone(); }
        if page.predecessor.as_ref().is_some_and(|period| period.id == updated.id) { page.predecessor = Some(updated.clone()); }
    }
}

async fn open_transfer_rows(grpc: &mut GrpcClient, state: &mut AppState, config: &Config, focus: &mut ClientFocusManager,
    profile: &str, table: &str, period_id: i64) -> Result<AppAction> {
    use crate::services::ui_service::{UiService, FormFilterInitialPosition};
    use common::proto::komp_ac::search::{ColumnConstraint, MatchMode, SearchOrder, SearchOrderDirection};
    let path = format!("{profile}/{table}");
    crate::pages::forms::loader::ensure_form_loaded_and_count(grpc, state, config, focus, profile, table).await?;
    let mut next = state.form_state_for_path_ref(&path).cloned().context("Transfer form is unavailable")?;
    let filter = crate::pages::forms::FormFilter {
        free_query: String::new(), constraints: vec![ColumnConstraint { column: "target_period_id".into(), query: period_id.to_string(), mode: MatchMode::Exact as i32 }],
        order: Some(SearchOrder { column: "id".into(), direction: SearchOrderDirection::Asc as i32 }), locked_values: Default::default(),
    };
    let first = grpc.search(profile.into(), Some(table.into()), String::new(), filter.constraints.clone(), Some(1), Some(0), filter.order.clone()).await?;
    let position = first.hits.first().map(|hit| FormFilterInitialPosition::Selected { record_id: hit.id, offset: 0 })
        .unwrap_or(FormFilterInitialPosition::NewEntry);
    UiService::apply_form_filter(grpc, &mut next, filter, position).await?;
    state.cache_form_draft_for_path(&path);
    *state.form_state_for_path(&path).context("Transfer form is unavailable")? = next;
    state.apply_form_draft_for_current_row(&path);
    Ok(AppAction::Navigate(AppView::Form(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_keeps_original_profile_period_and_exact_preview() {
        let (tx1, _) = tokio::sync::mpsc::channel(1);
        let mut state = AppState::new(tx1, tokio::sync::mpsc::channel(1).0, tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0, tokio::sync::mpsc::channel(1).0, tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0, tokio::sync::mpsc::channel(1).0).unwrap();
        let period = Period::try_from(AccountingPeriod {
            id: 7, profile_name: "company-a".into(), period_start: "2026-01-01".into(), period_end: "2026-01-31".into(),
            status: AccountingPeriodStatus::Open as i32, period_type: AccountingPeriodType::Month as i32, ..Default::default()
        }).unwrap();
        let raw = "[ { \"server_evidence\": 1, \"difference\": \"0.100\" } ]";
        let action = confirm(&mut state, Mutation::Close { profile: "company-a".into(), period, preview: raw.into() });
        state.selected_profile = Some("company-b".into());
        assert!(matches!(action, AppAction::ShowDialog { purpose: crate::ui::DialogPurpose::AccountingMutation, .. }));
        let Mutation::Close { profile, period, preview } = state.accounting.pending.take().unwrap() else { panic!("Expected a close request"); };
        assert_eq!(profile, "company-a");
        assert_eq!(period.id, 7);
        assert_eq!(preview, raw);
    }
}
