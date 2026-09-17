use super::{model::Period, state::*};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Context, Result, ensure};
use common::proto::komp_ac::{accounting::JournalSummary, search::{SearchOrder, SearchOrderDirection}};
use jiff::civil::Date;
use rust_decimal::Decimal;
use std::collections::{BTreeSet, HashSet};

pub async fn permissions(grpc: &GrpcClient) -> Result<Permissions> {
    let token = grpc.auth_token.as_deref().context("Sign in to open accounting")?;
    let mut auth = komp_app::auth::AuthClient::with_channel(grpc.channel()).await?;
    Ok(Permissions { snapshot: auth.get_authorization(token).await? })
}

pub async fn periods(grpc: &mut GrpcClient, profile: &str) -> Result<Vec<Period>> {
    let response = grpc.list_accounting_periods(profile.to_string()).await?;
    let mut periods = response.periods.into_iter().map(Period::try_from).collect::<Result<Vec<_>>>()?;
    ensure!(periods.iter().all(|period| period.profile == profile), "Server returned a period from another profile");
    periods.sort_by_key(|period| (period.start, period.id));
    Ok(periods)
}

pub async fn refresh(grpc: &mut GrpcClient, state: &mut AppState, profile: &str) -> Result<()> {
    let permissions = permissions(grpc).await?;
    ensure!(permissions.permits(Access::ReadJournal, profile, ""), "No journal read permission for {profile}");
    let periods = periods(grpc, profile).await?;
    let approval = grpc.get_profile_approval(profile.to_string()).await?;
    if let Some(page) = state.accounting.pages.get_mut(profile) {
        page.periods = periods;
        page.permissions = permissions;
        page.approval = approval;
        if !page.periods.iter().any(|period| Some(period.id) == page.selected_id) {
            page.selected_id = page.periods.last().map(|period| period.id);
        }
        if page.mode == FormMode::Period { page.show_period(); }
    } else {
        state.accounting.pages.insert(profile.to_string(), AccountingPage::new(profile.to_string(), periods, approval, permissions));
    }
    Ok(())
}

pub async fn predecessor(grpc: &mut GrpcClient, state: &AppState, period: &Period) -> Result<Option<Period>> {
    let Some(id) = period.previous_id else { return Ok(None); };
    if let Some(found) = state.accounting.pages.values().flat_map(|page| page.periods.iter()).find(|candidate| candidate.id == id) {
        let profile = found.profile.clone();
        return Ok(Some(periods(grpc, &profile).await?.into_iter().find(|period| period.id == id).context("Predecessor no longer exists")?));
    }
    let permissions = permissions(grpc).await?;
    for profile in &state.profile_tree.profiles {
        if profile.name == period.profile || !permissions.permits(Access::ReadJournal, &profile.name, "") { continue; }
        if let Some(found) = periods(grpc, &profile.name).await?.into_iter().find(|candidate| candidate.id == id) {
            return Ok(Some(found));
        }
    }
    anyhow::bail!("Cannot read predecessor #{id}; journal access to its profile is required")
}

pub async fn predecessor_candidates(grpc: &mut GrpcClient, state: &AppState, profile: &str) -> Result<Vec<Period>> {
    let access = permissions(grpc).await?;
    let mut candidates = Vec::new();
    for other in &state.profile_tree.profiles {
        if other.name == profile || !access.permits(Access::ReadJournal, &other.name, "") { continue; }
        candidates.extend(periods(grpc, &other.name).await?);
    }
    let referenced: HashSet<_> = candidates.iter().filter_map(|period| period.previous_id).collect();
    candidates.retain(|period| !referenced.contains(&period.id));
    candidates.sort_by_key(|period| std::cmp::Reverse(period.end));
    Ok(candidates)
}

pub async fn journals(grpc: &mut GrpcClient, profile: &str) -> Result<Vec<JournalSummary>> {
    let mut rows = Vec::new();
    let mut token = String::new();
    let mut seen = HashSet::new();
    loop {
        let response = grpc.search_journals(profile.to_string(), String::new(), 250, token).await?;
        for row in response.journals {
            row.period_start.parse::<Date>().context("Invalid journal period start")?;
            row.period_end.parse::<Date>().context("Invalid journal period end")?;
            row.balance.parse::<Decimal>().context("Invalid journal balance")?;
            rows.push(row);
        }
        token = response.next_page_token;
        if token.is_empty() { break; }
        ensure!(seen.insert(token.clone()), "Server repeated a journal page token");
    }
    rows.sort_by(|left, right| (&left.period_start, left.journal_id).cmp(&(&right.period_start, right.journal_id)));
    Ok(rows)
}

pub fn matches_journal(row: &JournalSummary, period: &Period, filter: JournalFilter) -> Result<bool> {
    let start = row.period_start.parse::<Date>()?;
    let end = row.period_end.parse::<Date>()?;
    Ok(match filter {
        JournalFilter::Blocking => !row.closed && start <= period.end,
        JournalFilter::Period => end >= period.start && start <= period.end,
        JournalFilter::Unbalanced => end >= period.start && start <= period.end && !row.balance.parse::<Decimal>()?.is_zero(),
    })
}

pub async fn accounts(grpc: &mut GrpcClient, profile: &str) -> Result<Vec<String>> {
    let mut accounts = BTreeSet::new();
    let mut offset = 0;
    loop {
        let result = grpc.search(
            profile.to_string(), Some("ledger_accounts".to_string()), String::new(), Vec::new(), Some(250), Some(offset),
            Some(SearchOrder { column: "id".to_string(), direction: SearchOrderDirection::Asc as i32 }),
        ).await?;
        let count = result.hits.len();
        if count == 0 { break; }
        let before = accounts.len();
        for hit in result.hits {
            let content: serde_json::Value = serde_json::from_str(&hit.content_json)?;
            let path = content.get("full_path").and_then(serde_json::Value::as_str).context("Account row is missing its full path")?;
            accounts.insert(path.to_string());
        }
        ensure!(accounts.len() > before, "Server repeated an account page");
        offset += count as u32;
    }
    Ok(accounts.into_iter().collect())
}

pub async fn transfer_tables(grpc: &mut GrpcClient, profile: &str) -> Result<Vec<String>> {
    let details = grpc.get_profile_details(profile.to_string()).await?;
    let mut tables: Vec<_> = details.tables.into_iter().filter(|table| {
        table.profile_name == profile && table.columns.iter().any(|column| {
            let kind = column.field_type.to_lowercase();
            kind == "accounting_transfer" || kind.starts_with("accounting_transfer_")
        })
    }).map(|table| table.name).collect();
    tables.sort();
    Ok(tables)
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::accounting::{AccountingPeriod, AccountingPeriodStatus, AccountingPeriodType};

    #[test]
    fn close_blockers_include_earlier_balanced_open_journals() {
        let period = Period::try_from(AccountingPeriod {
            id: 1, profile_name: "a".into(), period_start: "2026-02-01".into(), period_end: "2026-02-28".into(),
            status: AccountingPeriodStatus::Open as i32, period_type: AccountingPeriodType::Month as i32, ..Default::default()
        }).unwrap();
        let mut row = JournalSummary { period_start: "2026-01-01".into(), period_end: "2026-01-31".into(), balance: "0".into(), closed: false, ..Default::default() };
        assert!(matches_journal(&row, &period, JournalFilter::Blocking).unwrap());
        assert!(!matches_journal(&row, &period, JournalFilter::Period).unwrap());
        row.closed = true;
        assert!(!matches_journal(&row, &period, JournalFilter::Blocking).unwrap());
        row.closed = false;
        row.period_start = "2026-03-01".into();
        row.period_end = "2026-03-31".into();
        assert!(!matches_journal(&row, &period, JournalFilter::Blocking).unwrap());
    }
}
