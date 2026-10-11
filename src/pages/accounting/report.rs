use super::{model::{Period, parse_revaluation}, state::ReportKind};
use crate::config::colors::themes::Theme;
use crate::interaction::action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::pages::preview::{PreviewDocument, PreviewTarget};
use crate::services::grpc_client::GrpcClient;
use anyhow::{Context, Result, ensure};
use common::proto::komp_ac::accounting::{CarryForwardLine, CarryForwardShare, CarryForwardValueKind, ListPeriodBalancesResponse, OpeningBalanceStatus};
use ratatui::{Frame, layout::{Alignment, Constraint, Layout, Rect}, widgets::{Cell, Paragraph, Row, Table, Wrap}};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
use tui_pages::canvas::CanvasAction;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Debug)]
pub struct ReportDocument {
    pub title: String,
    pub summary: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub totals: Option<Vec<String>>,
    pub numeric: Vec<usize>,
    row: AtomicUsize,
    column: AtomicUsize,
}

impl ReportDocument {
    pub fn new(title: impl Into<String>, summary: impl Into<String>, headers: &[&str], rows: Vec<Vec<String>>, numeric: Vec<usize>) -> Self {
        Self { title: title.into(), summary: summary.into(), headers: headers.iter().map(|s| s.to_string()).collect(), rows, totals: None, numeric, row: AtomicUsize::new(0), column: AtomicUsize::new(0) }
    }

    pub fn scroll(&self, action: &ResolvedAction) -> bool {
        let (vertical, delta) = match action {
            ResolvedAction::Canvas(CanvasAction::MoveUp)
            | ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Up)) => (true, -1),
            ResolvedAction::Canvas(CanvasAction::MoveDown)
            | ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Down)) => (true, 1),
            ResolvedAction::Canvas(CanvasAction::MoveLeft)
            | ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Left)) => (false, -1),
            ResolvedAction::Canvas(CanvasAction::MoveRight)
            | ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Right)) => (false, 1),
            ResolvedAction::Intent(tui_pages::InteractionIntent::Move(tui_pages::InteractionMovement::Next)) => (true, 1),
            ResolvedAction::Intent(tui_pages::InteractionIntent::Move(tui_pages::InteractionMovement::Previous)) => (true, -1),
            _ => return false,
        };
        let (offset, max) = if vertical { (&self.row, self.rows.len().saturating_sub(1)) }
            else { (&self.column, self.headers.len().saturating_sub(2)) };
        let current = offset.load(Ordering::Relaxed);
        offset.store(current.saturating_add_signed(delta).min(max), Ordering::Relaxed);
        true
    }

    fn columns(&self, width: u16) -> (Vec<usize>, Vec<Constraint>) {
        let widths: Vec<u16> = self.headers.iter().enumerate().map(|(index, header)| {
            let length = self.rows.iter().chain(self.totals.iter())
                .filter_map(|row| row.get(index)).map(|s| s.width()).chain([header.width()]).max().unwrap_or(1);
            let length = if index == 0 { length.min(28) } else { length };
            length.min(u16::MAX as usize) as u16
        }).collect();
        if widths.is_empty() { return (Vec::new(), Vec::new()); }
        if widths.len() == 1 { return (vec![0], vec![Constraint::Length(width)]); }
        let first_width = widths[0].min(width.saturating_div(2).max(1));
        let mut remaining = width.saturating_sub(first_width);
        let mut columns = vec![0];
        let mut constraints = vec![Constraint::Length(first_width)];
        for index in (1 + self.column.load(Ordering::Relaxed))..widths.len() {
            let required = widths[index].saturating_add(2);
            if required > remaining && columns.len() > 1 { break; }
            if remaining <= 2 { break; }
            columns.push(index);
            constraints.push(Constraint::Length(widths[index].min(remaining - 2)));
            remaining = remaining.saturating_sub(required);
        }
        (columns, constraints)
    }

    pub fn render_table(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        if area.width == 0 || area.height == 0 { return; }
        let summary_height = if self.summary.is_empty() { 0 } else {
            self.summary.lines().map(|line| line.width().max(1).div_ceil(area.width.max(1) as usize))
                .sum::<usize>().min(area.height.saturating_sub(3) as usize) as u16
        };
        let (columns, widths) = self.columns(area.width);
        let make_row = |values: &[String]| {
            let mut height = 1;
            let cells = columns.iter().zip(&widths).map(|(index, width)| {
                let Constraint::Length(width) = width else { unreachable!() };
                let lines = wrap_cell(values.get(*index).map_or("", String::as_str), *width);
                height = height.max(lines.len().min(u16::MAX as usize) as u16);
                let alignment = if self.numeric.contains(index) { Alignment::Right } else { Alignment::Left };
                Cell::from(ratatui::text::Text::from(lines.into_iter().map(|line| ratatui::text::Line::from(line).alignment(alignment)).collect::<Vec<_>>()))
            }).collect::<Vec<_>>();
            (Row::new(cells).height(height), height)
        };
        let (header, header_height) = make_row(&self.headers);
        let total = self.totals.as_ref().map(|values| make_row(values));
        let chunks = Layout::vertical([
            Constraint::Length(summary_height), Constraint::Min(1),
            Constraint::Length(total.as_ref().map_or(0, |(_, height)| *height)), Constraint::Length(1),
        ]).split(area);
        frame.render_widget(Paragraph::new(self.summary.as_str()).style(theme.muted).wrap(Wrap { trim: false }), chunks[0]);
        let offset = self.row.load(Ordering::Relaxed).min(self.rows.len().saturating_sub(1));
        let mut available = chunks[1].height.saturating_sub(header_height);
        let mut visible = Vec::new();
        for values in self.rows.iter().skip(offset) {
            if available == 0 { break; }
            let (row, height) = make_row(values);
            if height > available && !visible.is_empty() { break; }
            available = available.saturating_sub(height);
            visible.push(row);
        }
        let count = visible.len();
        frame.render_widget(Table::new(visible, widths.clone()).header(header.style(theme.statusline))
            .column_spacing(2).style(theme.text), chunks[1]);
        if let Some((total, _)) = total {
            frame.render_widget(Table::new([total], widths).column_spacing(2).style(theme.statusline), chunks[2]);
        }
        let status = if self.rows.is_empty() { "No report data".to_string() }
            else { format!("{}–{} / {}", offset + 1, offset + count, self.rows.len()) };
        let status = if columns.len() < self.headers.len() { format!("{status} · scroll horizontally for more columns") } else { status };
        frame.render_widget(Paragraph::new(status).alignment(Alignment::Right).style(theme.muted), chunks[3]);
    }

}

fn wrap_cell(value: &str, width: u16) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut used = 0;
    for ch in value.chars() {
        let length = ch.width().unwrap_or(0) as u16;
        if ch == '\n' || (used + length > width.max(1) && used > 0) {
            lines.push(String::new());
            used = 0;
        }
        if ch != '\n' { lines.last_mut().unwrap().push(ch); used += length; }
    }
    lines
}

impl PreviewDocument for ReportDocument {
    fn title(&self) -> String { self.title.clone() }
    fn render(&self, frame: &mut Frame, area: Rect, theme: &Theme) { self.render_table(frame, area, theme); }
    fn handle_action(&self, action: &ResolvedAction) -> bool { self.scroll(action) }
}

pub fn target(profile: &str, period_id: i64, kind: ReportKind) -> PreviewTarget {
    PreviewTarget::new(kind.name(), profile, period_id.to_string())
}

pub async fn load(grpc: &mut GrpcClient, target: &PreviewTarget, kind: ReportKind) -> Result<Arc<dyn PreviewDocument>, String> {
    load_document(grpc, target, kind).await.map(|document| Arc::new(document) as Arc<dyn PreviewDocument>)
        .map_err(|error| format!("{error:#}"))
}

async fn load_document(grpc: &mut GrpcClient, target: &PreviewTarget, kind: ReportKind) -> Result<ReportDocument> {
    let id: i64 = target.resource_id.parse()?;
    let periods = grpc.list_accounting_periods(target.profile_name.clone()).await?;
    let period = periods.periods.into_iter().find(|period| period.id == id).context("Period not found in this profile")?;
    let period = Period::try_from(period)?;
    let title = format!("{} / {}", period.label(), kind.name());
    let summary = if period.is_open() { "Calculated from closed journals; open journals are excluded." } else { "Frozen period balances." };
    if kind == ReportKind::Trial {
        let report = grpc.get_trial_balance(id).await?;
        let rows = report.rows.into_iter().map(|row| vec![
            format!("{}{}", "  ".repeat(row.depth.min(20) as usize), row.account),
            row.opening_debit, row.opening_credit, row.period_debit, row.period_credit, row.closing_debit, row.closing_credit,
        ]).collect();
        let mut document = ReportDocument::new(title, format!("{} · {summary}", report.currency),
            &["Account", "Opening Dr", "Opening Cr", "Period Dr", "Period Cr", "Closing Dr", "Closing Cr"], rows, (1..7).collect());
        document.totals = report.totals.map(|row| vec!["Total".into(), row.opening_debit, row.opening_credit, row.period_debit, row.period_credit, row.closing_debit, row.closing_credit]);
        return Ok(document);
    }
    if kind == ReportKind::Opening {
        let opening = grpc.list_carry_forward(id).await?;
        let mut rows = Vec::new();
        for source in &opening.sources {
            let status = opening_status(source.status)?;
            let from = if source.source_profile_name.is_empty() { "first year".to_string() } else { source.source_profile_name.clone() };
            for line in opening.lines.iter().filter(|line| line.transfer_id == source.transfer_id) {
                let value = format!("{from}: {}", carry_value(line)?);
                rows.push(vec![value.clone(), line.target_account.clone(), line.currency.clone(), line.amount.clone(), status.clone()]);
                if !line.quantity.is_empty() {
                    rows.push(vec![value, line.target_account.clone(), line.denomination_currency.clone(), line.quantity.clone(), status.clone()]);
                }
            }
            for row in &source.left_behind_balances {
                rows.push(vec![format!("{from}/{}", row.source_account), "Not carried".into(), row.currency.clone(), row.balance.clone(), status.clone()]);
            }
            for row in &source.left_behind_quantities {
                rows.push(vec![format!("{from}/{}", row.source_account), "Not carried".into(), row.denomination_currency.clone(), row.quantity.clone(), status.clone()]);
            }
        }
        let mut checks = vec![format!("Opening total {} {}", opening.opening_total, opening.currency)];
        let used_twice = opening.sources.iter().flat_map(|source| source.accounts_used_twice.iter().cloned()).collect::<Vec<_>>();
        if !used_twice.is_empty() { checks.push(format!("carried more than once: {}", used_twice.join(", "))); }
        for issue in &opening.split_issues {
            checks.push(format!("value {} of {} leaves {} unassigned", issue.value_id, issue.value, issue.unassigned));
        }
        return Ok(ReportDocument::new(title, format!("{}. Accounts without a destination open at zero; edit the carry-forward tables in forms.", checks.join("; ")),
            &["Value", "Target", "Currency", "Amount", "Status"], rows, vec![3]));
    }
    let balances = grpc.list_period_balances(id, false).await?;
    let rows = match kind {
        ReportKind::Book => balances.balances.into_iter().map(|row| vec![row.account, row.currency, row.opening_balance, row.period_debit, row.period_credit, row.closing_balance]).collect(),
        ReportKind::Denomination => balances.denomination_balances.into_iter().map(|row| vec![row.account, row.denomination_currency, row.opening_quantity, row.period_debit_quantity, row.period_credit_quantity, row.closing_quantity]).collect(),
        _ => unreachable!(),
    };
    Ok(ReportDocument::new(title, format!("{summary} Signed nets are debit-positive."),
        &["Account", "Currency", "Opening", "Debit", "Credit", "Closing"], rows, (2..6).collect()))
}

/// What a carry-forward line carries, as one readable label.
pub fn carry_value(line: &CarryForwardLine) -> Result<String> {
    let value = match CarryForwardValueKind::try_from(line.kind)? {
        CarryForwardValueKind::Balance => format!("balance {}", line.source_account),
        CarryForwardValueKind::Result => {
            let classes = line.result_classes.iter().map(|class| super::model::statement_class_code(*class)).collect::<Result<Vec<_>>>()?;
            format!("result {}", classes.join("+"))
        }
        CarryForwardValueKind::Manual => format!("manual {} {}", line.manual_amount, line.currency),
        CarryForwardValueKind::Unspecified => anyhow::bail!("Missing carry-forward value kind"),
    };
    let share = match CarryForwardShare::try_from(line.share)? {
        CarryForwardShare::Whole => String::new(),
        CarryForwardShare::Fixed => format!(", part {}", line.share_amount),
        CarryForwardShare::Percent => format!(", {} %", line.share_amount),
        CarryForwardShare::Rest => ", rest".to_string(),
        CarryForwardShare::Unspecified => anyhow::bail!("Missing carry-forward share"),
    };
    Ok(format!("{value}{share}"))
}

pub fn opening_status(value: i32) -> Result<String> {
    let status = OpeningBalanceStatus::try_from(value)?;
    ensure!(status != OpeningBalanceStatus::Unspecified, "Missing opening balance status");
    Ok(if status == OpeningBalanceStatus::Final { "Final" } else { "Provisional" }.into())
}

pub fn close_document(period: &Period, balances: &ListPeriodBalancesResponse, blockers: &[String]) -> Result<ReportDocument> {
    if !blockers.is_empty() {
        return Ok(ReportDocument::new(format!("{} / close review", period.label()),
            format!("{} blockers. Resolve them, then refresh this review.", blockers.len()),
            &["Close blocker"], blockers.iter().map(|blocker| vec![blocker.clone()]).collect(), vec![]));
    }
    let valuations = parse_revaluation(&balances.revaluation_preview)?;
    let mut rows = Vec::new();
    for row in valuations {
        let entries = row.entries()?.map(|(debit, credit, amount)| (debit.to_string(), credit.to_string(), amount.to_string()));
        rows.push(vec![row.rule.account, row.rule.currency, row.quantity, row.book_currency, row.previous_book_value, row.closing_value, row.difference, row.basis_date, row.rate_source, row.rate_date,
            entries.as_ref().map_or(String::new(), |(debit, _, _)| debit.clone()),
            entries.as_ref().map_or(String::new(), |(_, credit, _)| credit.clone()),
            entries.map_or(String::new(), |(_, _, amount)| amount)]);
    }
    let mut summary = String::new();
    summary.push_str(if rows.is_empty() { "No currency adjustments. " } else { "Review the currency adjustments and posting accounts. " });
    summary.push_str("Closing freezes balances. Save confirms; refresh reloads this review.");
    Ok(ReportDocument::new(format!("{} / close review", period.label()), summary,
        &["Account", "Currency", "Quantity", "Book CCY", "Before", "After", "Change", "Basis date", "Rate source", "Rate date", "Debit account", "Credit account", "Posting amount"], rows, vec![2, 4, 5, 6, 12]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_preserves_every_digit_of_long_amounts() {
        let amount = "-12345678901234567890.0012300";
        assert_eq!(wrap_cell(amount, 8).concat(), amount);
        assert!(wrap_cell(amount, 8).iter().all(|line| line.width() <= 8));
    }

    #[test]
    fn blockers_are_scrollable_rows_even_when_revaluation_is_unavailable() {
        let period = Period::try_from(common::proto::komp_ac::accounting::AccountingPeriod {
            id: 1, profile_name: "a".into(), period_start: "2026-01-01".into(), period_end: "2026-01-31".into(),
            status: 1, period_type: 1, ..Default::default()
        }).unwrap();
        let blockers = (0..100).map(|id| format!("Open journal #{id}")).collect::<Vec<_>>();
        let report = close_document(&period, &ListPeriodBalancesResponse::default(), &blockers).unwrap();
        assert_eq!(report.rows.len(), 100);
        assert_eq!(report.columns(80).1, vec![Constraint::Length(80)]);
        for _ in 0..100 { report.scroll(&ResolvedAction::Canvas(CanvasAction::MoveDown)); }
        assert_eq!(report.row.load(Ordering::Relaxed), 99);
    }

    #[test]
    fn narrow_reports_keep_the_account_and_allow_reaching_last_column() {
        let document = ReportDocument::new("", "", &["Account", "Opening", "Closing"], vec![vec!["311".into(), "123456789.01".into(), "123456790.01".into()]], vec![1, 2]);
        let (before, _) = document.columns(24);
        assert_eq!(before, vec![0, 1]);
        document.scroll(&ResolvedAction::Canvas(CanvasAction::MoveRight));
        assert_eq!(document.columns(24).0, vec![0, 2]);
        document.scroll(&ResolvedAction::Canvas(CanvasAction::MoveRight));
        assert_eq!(document.columns(24).0, vec![0, 2]);
    }
}
