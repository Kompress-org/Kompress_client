pub mod preview;

use crate::config::colors::themes::Theme;
use common::proto::komp_ac::accounting::{Journal, JournalSide};
use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table},
};

pub(super) fn render_journal(frame: &mut Frame, area: Rect, theme: &Theme, journal: &Journal) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    let is_balanced = journal
        .balance
        .parse::<rust_decimal::Decimal>()
        .is_ok_and(|balance| balance == rust_decimal::Decimal::ZERO);
    let status_style = if is_balanced {
        theme.success
    } else {
        theme.warning
    };
    let lock_status = if journal.closed { "closed" } else { "open" };
    let summary = Line::from(vec![
        Span::styled(format!("{} · ", journal.currency), theme.text),
        Span::styled(
            format!(
                "debit {} · credit {} · balance {} · {}",
                journal.total_debit, journal.total_credit, journal.balance, lock_status
            ),
            status_style,
        ),
    ]);

    let rows = journal.lines.iter().map(|line| {
        let (debit, credit) = match JournalSide::try_from(line.side) {
            Ok(JournalSide::Debit) => (line.amount.as_str(), ""),
            Ok(JournalSide::Credit) => ("", line.amount.as_str()),
            _ => ("", ""),
        };
        let source = if line.source_table_name.is_empty() {
            String::new()
        } else {
            format!("{}:{}", line.source_table_name, line.source_record_id)
        };
        Row::new(vec![
            Cell::from(line.line_number.to_string()),
            Cell::from(line.account.as_str()),
            Cell::from(debit),
            Cell::from(credit),
            Cell::from(source),
            Cell::from(line.description.as_str()),
        ])
        .style(if line.deleted {
            theme.muted
        } else {
            theme.text
        })
    });

    let table = Table::new(
        rows,
        [
            Constraint::Length(4),
            Constraint::Length(10),
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Length(18),
            Constraint::Min(12),
        ],
    )
    .header(
        Row::new(["#", "Account", "Debit", "Credit", "Source", "Description"])
            .style(theme.statusline),
    )
    .column_spacing(1);

    let chunks =
        ratatui::layout::Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).split(area);
    frame.render_widget(Paragraph::new(summary), chunks[0]);
    frame.render_widget(table, chunks[1]);
}
