use super::{
    model::{Period, parse_revaluation},
    state::ReportKind,
};
use crate::config::colors::themes::Theme;
use crate::interaction::action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::pages::preview::{PreviewDocument, PreviewTarget};
use crate::services::grpc_client::GrpcClient;
use anyhow::{Context, Result, ensure};
use common::iso_money::{format_decimal, money_from_decimal, money_from_proto, money_text};
use common::proto::kompress::accounting::{
    CarryForwardAllocation, CarryForwardProblem, CarryForwardProblemKind, ListCarryForwardResponse,
    ListPeriodBalancesResponse, OpeningBalanceStatus,
};
use common::proto::kompress::common::Money;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    widgets::{Cell, Paragraph, Row, Table, Wrap},
};
use rust_decimal::Decimal;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tui_pages::InteractionMovement;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Debug)]
pub struct ReportDocument {
    pub title: String,
    pub summary: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub totals: Option<Vec<String>>,
    pub numeric: Vec<usize>,
    row: usize,
    column: usize,
}

/// One step through a report: rows move like any list, columns sideways.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportScroll {
    Row(InteractionMovement),
    PreviousColumn,
    NextColumn,
}

impl ReportDocument {
    pub fn new(
        title: impl Into<String>,
        summary: impl Into<String>,
        headers: &[&str],
        rows: Vec<Vec<String>>,
        numeric: Vec<usize>,
    ) -> Self {
        Self {
            title: title.into(),
            summary: summary.into(),
            headers: headers.iter().map(|s| s.to_string()).collect(),
            rows,
            totals: None,
            numeric,
            row: 0,
            column: 0,
        }
    }

    pub fn scroll(&mut self, scroll: ReportScroll) -> bool {
        let last_row = self.rows.len().saturating_sub(1);
        match scroll {
            ReportScroll::Row(movement) => {
                self.row = match movement {
                    InteractionMovement::Next => self.row.saturating_add(1),
                    InteractionMovement::Previous => self.row.saturating_sub(1),
                    InteractionMovement::PageNext(rows) => self.row.saturating_add(rows),
                    InteractionMovement::PagePrevious(rows) => self.row.saturating_sub(rows),
                    InteractionMovement::First => 0,
                    InteractionMovement::Last => last_row,
                }
                .min(last_row);
            }
            ReportScroll::PreviousColumn => self.column = self.column.saturating_sub(1),
            ReportScroll::NextColumn => {
                self.column = (self.column + 1).min(self.headers.len().saturating_sub(2));
            }
        }
        true
    }

    fn columns(&self, width: u16) -> (Vec<usize>, Vec<Constraint>) {
        let widths: Vec<u16> = self
            .headers
            .iter()
            .enumerate()
            .map(|(index, header)| {
                let length = self
                    .rows
                    .iter()
                    .chain(self.totals.iter())
                    .filter_map(|row| row.get(index))
                    .map(|s| s.width())
                    .chain([header.width()])
                    .max()
                    .unwrap_or(1);
                let length = if index == 0 { length.min(28) } else { length };
                length.min(u16::MAX as usize) as u16
            })
            .collect();
        if widths.is_empty() {
            return (Vec::new(), Vec::new());
        }
        if widths.len() == 1 {
            return (vec![0], vec![Constraint::Length(width)]);
        }
        let first_width = widths[0].min(width.saturating_div(2).max(1));
        let mut remaining = width.saturating_sub(first_width);
        let mut columns = vec![0];
        let mut constraints = vec![Constraint::Length(first_width)];
        for index in (1 + self.column)..widths.len() {
            let required = widths[index].saturating_add(2);
            if required > remaining && columns.len() > 1 {
                break;
            }
            if remaining <= 2 {
                break;
            }
            columns.push(index);
            constraints.push(Constraint::Length(widths[index].min(remaining - 2)));
            remaining = remaining.saturating_sub(required);
        }
        (columns, constraints)
    }

    pub fn render_table(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        self.render_table_from(frame, area, theme, self.row);
    }

    /// Render with `row` at the top, for a host that tracks the row itself.
    pub fn render_table_from(&self, frame: &mut Frame, area: Rect, theme: &Theme, row: usize) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let summary_height = if self.summary.is_empty() {
            0
        } else {
            self.summary
                .lines()
                .map(|line| line.width().max(1).div_ceil(area.width.max(1) as usize))
                .sum::<usize>()
                .min(area.height.saturating_sub(3) as usize) as u16
        };
        let (columns, widths) = self.columns(area.width);
        let make_row = |values: &[String]| {
            let mut height = 1;
            let cells = columns
                .iter()
                .zip(&widths)
                .map(|(index, width)| {
                    let Constraint::Length(width) = width else {
                        unreachable!()
                    };
                    let lines = wrap_cell(values.get(*index).map_or("", String::as_str), *width);
                    height = height.max(lines.len().min(u16::MAX as usize) as u16);
                    let alignment = if self.numeric.contains(index) {
                        Alignment::Right
                    } else {
                        Alignment::Left
                    };
                    Cell::from(ratatui::text::Text::from(
                        lines
                            .into_iter()
                            .map(|line| ratatui::text::Line::from(line).alignment(alignment))
                            .collect::<Vec<_>>(),
                    ))
                })
                .collect::<Vec<_>>();
            (Row::new(cells).height(height), height)
        };
        let (header, header_height) = make_row(&self.headers);
        let total = self.totals.as_ref().map(|values| make_row(values));
        let chunks = Layout::vertical([
            Constraint::Length(summary_height),
            Constraint::Min(1),
            Constraint::Length(total.as_ref().map_or(0, |(_, height)| *height)),
            Constraint::Length(1),
        ])
        .split(area);
        frame.render_widget(
            Paragraph::new(self.summary.as_str())
                .style(theme.muted)
                .wrap(Wrap { trim: false }),
            chunks[0],
        );
        let offset = row.min(self.rows.len().saturating_sub(1));
        let mut available = chunks[1].height.saturating_sub(header_height);
        let mut visible = Vec::new();
        for values in self.rows.iter().skip(offset) {
            if available == 0 {
                break;
            }
            let (row, height) = make_row(values);
            if height > available && !visible.is_empty() {
                break;
            }
            available = available.saturating_sub(height);
            visible.push(row);
        }
        let count = visible.len();
        frame.render_widget(
            Table::new(visible, widths.clone())
                .header(header.style(theme.statusline))
                .column_spacing(2)
                .style(theme.text),
            chunks[1],
        );
        if let Some((total, _)) = total {
            frame.render_widget(
                Table::new([total], widths)
                    .column_spacing(2)
                    .style(theme.statusline),
                chunks[2],
            );
        }
        let status = if self.rows.is_empty() {
            "No report data".to_string()
        } else {
            format!("{}–{} / {}", offset + 1, offset + count, self.rows.len())
        };
        let status = if columns.len() < self.headers.len() {
            format!("{status} · scroll horizontally for more columns")
        } else {
            status
        };
        frame.render_widget(
            Paragraph::new(status)
                .alignment(Alignment::Right)
                .style(theme.muted),
            chunks[3],
        );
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
        if ch != '\n' {
            if let Some(line) = lines.last_mut() {
                line.push(ch);
            }
            used += length;
        }
    }
    lines
}

impl PreviewDocument for ReportDocument {
    fn title(&self) -> String {
        self.title.clone()
    }
    fn render(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        self.render_table(frame, area, theme);
    }
    fn handle_action(&mut self, action: &ResolvedAction) -> bool {
        let scroll = match action {
            ResolvedAction::Intent(tui_pages::InteractionIntent::Move(movement)) => {
                ReportScroll::Row(*movement)
            }
            ResolvedAction::Keybind(KeybindAction::Navigation(navigation)) => match navigation {
                KeybindDefaults::Up | KeybindDefaults::Prev => {
                    ReportScroll::Row(InteractionMovement::Previous)
                }
                KeybindDefaults::Down | KeybindDefaults::Next => {
                    ReportScroll::Row(InteractionMovement::Next)
                }
                KeybindDefaults::Left => ReportScroll::PreviousColumn,
                KeybindDefaults::Right => ReportScroll::NextColumn,
                KeybindDefaults::Select | KeybindDefaults::Escape => return false,
            },
            _ => return false,
        };
        self.scroll(scroll)
    }
}

pub fn target(profile: &str, period_id: i64, kind: ReportKind) -> PreviewTarget {
    PreviewTarget::new(kind.name(), profile, period_id.to_string())
}

pub async fn load(
    grpc: &mut GrpcClient,
    target: &PreviewTarget,
    kind: ReportKind,
) -> Result<Arc<dyn PreviewDocument>, String> {
    load_document(grpc, target, kind)
        .await
        .map(|document| Arc::new(document) as Arc<dyn PreviewDocument>)
        .map_err(|error| format!("{error:#}"))
}

async fn load_document(
    grpc: &mut GrpcClient,
    target: &PreviewTarget,
    kind: ReportKind,
) -> Result<ReportDocument> {
    let id: i64 = target.resource_id.parse()?;
    let periods = grpc
        .list_accounting_periods(target.profile_name.clone())
        .await?;
    let period = periods
        .periods
        .into_iter()
        .find(|period| period.id == id)
        .context("Period not found in this profile")?;
    let period = Period::try_from(period)?;
    let title = format!("{} / {}", period.label(), kind.name());
    let summary = if period.is_open() {
        "Calculated from closed journals; open journals are excluded."
    } else {
        "Frozen period balances."
    };
    if kind == ReportKind::Trial {
        let report = grpc.get_trial_balance(id).await?;
        let rows = report
            .rows
            .into_iter()
            .map(|row| {
                vec![
                    format!("{}{}", "  ".repeat(row.depth.min(20) as usize), row.account),
                    shown(row.opening_debit),
                    shown(row.opening_credit),
                    shown(row.period_debit),
                    shown(row.period_credit),
                    shown(row.closing_debit),
                    shown(row.closing_credit),
                ]
            })
            .collect();
        let mut document = ReportDocument::new(
            title,
            format!("{} · {summary}", report.currency),
            &[
                "Account",
                "Opening Dr",
                "Opening Cr",
                "Period Dr",
                "Period Cr",
                "Closing Dr",
                "Closing Cr",
            ],
            rows,
            (1..7).collect(),
        );
        document.totals = report.totals.map(|row| {
            vec![
                "Total".into(),
                shown(row.opening_debit),
                shown(row.opening_credit),
                shown(row.period_debit),
                shown(row.period_credit),
                shown(row.closing_debit),
                shown(row.closing_credit),
            ]
        });
        return Ok(document);
    }
    if kind == ReportKind::Opening {
        let opening = grpc.list_carry_forward(id).await?;
        let (rows, checks) = opening_rows(&opening)?;
        let mut summary = vec![format!(
            "Opening total {} {}",
            shown_ref(&opening.opening_total), opening.currency
        )];
        summary.extend(checks);
        return Ok(ReportDocument::new(
            title,
            format!(
                "{}. Each account of the new year lists what flows into it. Accounts under Not carried open at zero; set up carry-forward in the desktop app or the carry-forward forms.",
                summary.join("; ")
            ),
            &["To account", "From", "Amount"],
            rows,
            vec![2],
        ));
    }
    let balances = grpc.list_period_balances(id, false).await?;
    let rows = match kind {
        ReportKind::Book => balances
            .balances
            .into_iter()
            .map(|row| {
                vec![
                    row.account,
                    row.currency,
                    shown(row.opening_balance),
                    shown(row.period_debit),
                    shown(row.period_credit),
                    shown(row.closing_balance),
                ]
            })
            .collect(),
        ReportKind::Denomination => balances
            .denomination_balances
            .into_iter()
            .map(|row| {
                vec![
                    row.account,
                    row.denomination_currency,
                    shown(row.opening_quantity),
                    shown(row.period_debit_quantity),
                    shown(row.period_credit_quantity),
                    shown(row.closing_quantity),
                ]
            })
            .collect(),
        _ => unreachable!(),
    };
    Ok(ReportDocument::new(
        title,
        format!("{summary} Signed nets are debit-positive."),
        &[
            "Account", "Currency", "Opening", "Debit", "Credit", "Closing",
        ],
        rows,
        (2..6).collect(),
    ))
}

/// One row per target account with its total, followed by what flows into
/// it. Accounts carried to themselves with nothing else flowing in are listed
/// once under Unchanged; accounts nothing carries under Not carried. The
/// second value lists the other checks.
pub fn opening_rows(opening: &ListCarryForwardResponse) -> Result<(Vec<Vec<String>>, Vec<String>)> {
    let mut rows = Vec::new();
    let mut checks = Vec::new();
    for source in &opening.sources {
        let status = opening_status(source.status)?;
        let from = if source.source_profile_name.is_empty() {
            "First year (typed amounts)".to_string()
        } else {
            source.source_profile_name.clone()
        };
        rows.push(vec![
            format!("{from} · {status}"),
            String::new(),
            String::new(),
        ]);
        let allocations = opening
            .allocations
            .iter()
            .filter(|allocation| allocation.transfer_id == source.transfer_id)
            .collect::<Vec<_>>();
        let moved = allocations
            .iter()
            .filter(|allocation| allocation.source_account != allocation.target_account)
            .map(|allocation| allocation.target_account.as_str())
            .collect::<BTreeSet<_>>();
        let mut streams = BTreeMap::<&str, Vec<&CarryForwardAllocation>>::new();
        let mut unchanged = Vec::new();
        for allocation in allocations {
            if allocation.source_account == allocation.target_account
                && !moved.contains(allocation.target_account.as_str())
            {
                unchanged.push(allocation);
            } else {
                streams
                    .entry(allocation.target_account.as_str())
                    .or_default()
                    .push(allocation);
            }
        }
        for (target, entries) in &streams {
            rows.push(vec![
                target.to_string(),
                String::new(),
                sum(
                    &opening.currency,
                    entries.iter().map(|allocation| allocation_amount(allocation)),
                )?,
            ]);
            entries
                .iter()
                .for_each(|allocation| entry_rows(&mut rows, allocation));
        }
        if !unchanged.is_empty() {
            rows.push(vec![
                "Unchanged".into(),
                format!("{} accounts", unchanged.len()),
                sum(
                    &opening.currency,
                    unchanged.iter().map(|allocation| allocation_amount(allocation)),
                )?,
            ]);
            unchanged
                .iter()
                .for_each(|allocation| entry_rows(&mut rows, allocation));
        }
        let problems = opening
            .problems
            .iter()
            .filter(|problem| problem.transfer_id == source.transfer_id);
        let (left, other): (Vec<_>, Vec<_>) =
            problems.partition(|problem| problem.kind == CarryForwardProblemKind::LeftBehind as i32);
        if !left.is_empty() {
            let amounts = left.iter().copied().map(problem_amount).collect::<Result<Vec<_>>>()?;
            rows.push(vec![
                "Not carried".into(),
                format!("{} accounts", left.len()),
                sum(
                    &opening.currency,
                    amounts.iter().map(|amount| Ok(*amount)),
                )?,
            ]);
            for (problem, amount) in left.into_iter().zip(amounts) {
                rows.push(vec![
                    String::new(),
                    problem.account.clone(),
                    amount.amount.clone(),
                ]);
                if let Some(quantity) = &problem.quantity {
                    rows.push(vec![
                        String::new(),
                        format!("{} quantity", problem.account),
                        format!("{} {}", quantity.amount, problem.denomination_currency),
                    ]);
                }
            }
        }
        for problem in other {
            checks.push(carry_problem(problem, opening)?);
        }
    }
    Ok((rows, checks))
}

fn entry_rows(rows: &mut Vec<Vec<String>>, allocation: &CarryForwardAllocation) {
    let source = if allocation.source_account.is_empty() {
        "typed amount".to_string()
    } else {
        allocation.source_account.clone()
    };
    rows.push(vec![
        String::new(),
        source.clone(),
        shown_ref(&allocation.amount).to_string(),
    ]);
    if let Some(quantity) = &allocation.quantity {
        rows.push(vec![
            String::new(),
            format!("{source} quantity"),
            format!(
                "{} {}",
                quantity.amount, allocation.denomination_currency
            ),
        ]);
    }
}

/// The amount text the server sent, already padded to its currency.
fn shown(value: Option<Money>) -> String {
    value.map(|money| money.amount).unwrap_or_default()
}

fn shown_ref(value: &Option<Money>) -> &str {
    value.as_ref().map_or("", |money| money.amount.as_str())
}

fn allocation_amount(allocation: &CarryForwardAllocation) -> Result<&Money> {
    allocation.amount.as_ref().with_context(|| {
        format!("Carry-forward allocation into {} has no amount", allocation.target_account)
    })
}

fn problem_amount(problem: &CarryForwardProblem) -> Result<&Money> {
    problem
        .amount
        .as_ref()
        .with_context(|| format!("Carry-forward problem for {} has no amount", problem.account))
}

/// Total of amounts; every one must be in `currency`.
fn sum<'a>(currency: &str, amounts: impl Iterator<Item = Result<&'a Money>>) -> Result<String> {
    let mut total = money_from_decimal(Decimal::ZERO, currency).map_err(anyhow::Error::msg)?;
    for amount in amounts {
        let amount = amount?;
        let amount = money_from_proto(amount)
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("Invalid carry-forward amount '{}'", amount.amount))?;
        total = total
            .add(amount)
            .map_err(anyhow::Error::msg)
            .context("Invalid carry-forward total")?;
    }
    Ok(money_text(&total))
}

/// One carry-forward check as one readable label; lines are named by their
/// label when they carry something.
pub fn carry_problem(
    problem: &CarryForwardProblem,
    opening: &ListCarryForwardResponse,
) -> Result<String> {
    let lines = problem
        .line_ids
        .iter()
        .map(|id| {
            opening
                .allocations
                .iter()
                .find(|allocation| allocation.line_id == *id && !allocation.line_label.is_empty())
                .map_or_else(
                    || format!("#{id}"),
                    |allocation| allocation.line_label.clone(),
                )
        })
        .collect::<Vec<_>>()
        .join(", ");
    Ok(match CarryForwardProblemKind::try_from(problem.kind)? {
        CarryForwardProblemKind::LeftBehind => {
            let amount = problem_amount(problem)?;
            format!("{} not carried: {} {}", problem.account, amount.amount, amount.currency)
        }
        CarryForwardProblemKind::UsedTwice => {
            format!("{} carried more than once by lines {lines}", problem.account)
        }
        CarryForwardProblemKind::RestConflict => format!(
            "{} named equally precisely by lines {lines}, so none takes it",
            problem.account
        ),
        CarryForwardProblemKind::MissingTarget => {
            format!("line {lines}: target {} does not exist", problem.account)
        }
        CarryForwardProblemKind::QuantityNotCarried => format!(
            "line {lines}: {} {} of {} not carried",
            shown_ref(&problem.quantity), problem.denomination_currency, problem.account
        ),
        CarryForwardProblemKind::FixedFromZero => {
            format!("line {lines}: takes an amount from accounts that hold nothing")
        }
        CarryForwardProblemKind::MatchesNothing => format!("line {lines}: reads no account"),
        CarryForwardProblemKind::Unbalanced => {
            let amount = problem_amount(problem)?;
            format!("carry-forward does not balance: difference {} {}", amount.amount, amount.currency)
        }
        CarryForwardProblemKind::Unspecified => anyhow::bail!("Missing carry-forward problem kind"),
    })
}

pub fn opening_status(value: i32) -> Result<String> {
    let status = OpeningBalanceStatus::try_from(value)?;
    ensure!(
        status != OpeningBalanceStatus::Unspecified,
        "Missing opening balance status"
    );
    Ok(if status == OpeningBalanceStatus::Final {
        "Final"
    } else {
        "Provisional"
    }
    .into())
}

pub fn close_document(
    period: &Period,
    balances: &ListPeriodBalancesResponse,
    blockers: &[String],
) -> Result<ReportDocument> {
    if !blockers.is_empty() {
        return Ok(ReportDocument::new(
            format!("{} / close review", period.label()),
            format!(
                "{} blockers. Resolve them, then refresh this review.",
                blockers.len()
            ),
            &["Close blocker"],
            blockers
                .iter()
                .map(|blocker| vec![blocker.clone()])
                .collect(),
            vec![],
        ));
    }
    let valuations = parse_revaluation(&balances.revaluation_preview)?;
    let mut rows = Vec::new();
    for row in valuations {
        let entries = row.entries()?.map(|(debit, credit, amount)| {
            (
                debit.to_string(),
                credit.to_string(),
                format_decimal(amount.amount()),
            )
        });
        rows.push(vec![
            row.rule.account,
            row.rule.currency,
            row.quantity,
            row.book_currency,
            row.previous_book_value,
            row.closing_value,
            row.difference,
            row.basis_date,
            row.rate_source,
            row.rate_date,
            entries
                .as_ref()
                .map_or(String::new(), |(debit, _, _)| debit.clone()),
            entries
                .as_ref()
                .map_or(String::new(), |(_, credit, _)| credit.clone()),
            entries.map_or(String::new(), |(_, _, amount)| amount),
        ]);
    }
    let mut summary = String::new();
    summary.push_str(if rows.is_empty() {
        "No currency adjustments. "
    } else {
        "Review the currency adjustments and posting accounts. "
    });
    summary.push_str("Closing freezes balances. Save confirms; refresh reloads this review.");
    Ok(ReportDocument::new(
        format!("{} / close review", period.label()),
        summary,
        &[
            "Account",
            "Currency",
            "Quantity",
            "Book CCY",
            "Before",
            "After",
            "Change",
            "Basis date",
            "Rate source",
            "Rate date",
            "Debit account",
            "Credit account",
            "Posting amount",
        ],
        rows,
        vec![2, 4, 5, 6, 12],
    ))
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
        let period = Period::try_from(common::proto::kompress::accounting::AccountingPeriod {
            id: 1,
            profile_name: "a".into(),
            period_start: "2026-01-01".into(),
            period_end: "2026-01-31".into(),
            status: 1,
            period_type: 1,
            ..Default::default()
        })
        .unwrap();
        let blockers = (0..100)
            .map(|id| format!("Open journal #{id}"))
            .collect::<Vec<_>>();
        let mut report =
            close_document(&period, &ListPeriodBalancesResponse::default(), &blockers).unwrap();
        assert_eq!(report.rows.len(), 100);
        assert_eq!(report.columns(80).1, vec![Constraint::Length(80)]);
        for _ in 0..100 {
            report.scroll(ReportScroll::Row(InteractionMovement::Next));
        }
        assert_eq!(report.row, 99);
    }

    #[test]
    fn opening_lists_what_flows_into_each_account_then_unchanged_and_not_carried() {
        use common::proto::kompress::accounting::CarryForwardSource;
        let allocation =
            |line_id: i64, source: &str, target: &str, amount: &str| CarryForwardAllocation {
                transfer_id: 1,
                line_id,
                source_account: source.into(),
                target_account: target.into(),
                amount: Some(Money { amount: amount.into(), currency: "EUR".into() }),
                ..Default::default()
            };
        let opening = ListCarryForwardResponse {
            currency: "EUR".into(),
            sources: vec![CarryForwardSource {
                transfer_id: 1,
                source_profile_name: "2026".into(),
                status: OpeningBalanceStatus::Final as i32,
                ..Default::default()
            }],
            allocations: vec![
                allocation(1, "211", "211", "900"),
                allocation(1, "431", "431", "200"),
                allocation(2, "602", "431", "3000"),
                allocation(2, "501", "431", "-1400"),
                allocation(3, "", "411", "5000.50"),
            ],
            problems: vec![
                CarryForwardProblem {
                    kind: CarryForwardProblemKind::LeftBehind as i32,
                    transfer_id: 1,
                    account: "378".into(),
                    amount: Some(Money { amount: "150".into(), currency: "EUR".into() }),
                    ..Default::default()
                },
                CarryForwardProblem {
                    kind: CarryForwardProblemKind::RestConflict as i32,
                    transfer_id: 1,
                    line_ids: vec![2, 4],
                    account: "501".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let (rows, checks) = opening_rows(&opening).unwrap();
        let rows = rows.iter().map(|row| row.join("|")).collect::<Vec<_>>();
        assert_eq!(
            rows,
            vec![
                "2026 · Final||",
                "411||5000.50",
                "|typed amount|5000.50",
                "431||1800.00",
                "|431|200",
                "|602|3000",
                "|501|-1400",
                "Unchanged|1 accounts|900.00",
                "|211|900",
                "Not carried|1 accounts|150.00",
                "|378|150",
            ]
        );
        assert_eq!(
            checks,
            vec!["501 named equally precisely by lines #2, #4, so none takes it"]
        );
    }

    #[test]
    fn narrow_reports_keep_the_account_and_allow_reaching_last_column() {
        let mut document = ReportDocument::new(
            "",
            "",
            &["Account", "Opening", "Closing"],
            vec![vec![
                "311".into(),
                "123456789.01".into(),
                "123456790.01".into(),
            ]],
            vec![1, 2],
        );
        let (before, _) = document.columns(24);
        assert_eq!(before, vec![0, 1]);
        document.scroll(ReportScroll::NextColumn);
        assert_eq!(document.columns(24).0, vec![0, 2]);
        document.scroll(ReportScroll::NextColumn);
        assert_eq!(document.columns(24).0, vec![0, 2]);
    }
}
