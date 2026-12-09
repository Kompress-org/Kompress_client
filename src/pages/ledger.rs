pub mod preview;

use crate::config::colors::themes::Theme;
use common::iso_money::money_from_proto;
use common::proto::kompress::accounting::{Journal, JournalSide};
use common::proto::kompress::common::Money;
use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table},
};
use unicode_width::UnicodeWidthStr;

const COLUMN_SPACING: u16 = 1;

/// The amount text the server sent, already padded to its currency.
fn shown(value: &Option<Money>) -> &str {
    value.as_ref().map_or("", |money| money.amount.as_str())
}
const COLUMN_COUNT: u16 = 6;

fn journal_column_widths(journal: &Journal, table_width: u16) -> [Constraint; 6] {
    let display_width = |value: &str| UnicodeWidthStr::width(value).min(u16::MAX as usize) as u16;
    let account_width = journal
        .lines
        .iter()
        .map(|line| display_width(&line.account))
        .max()
        .unwrap_or_default()
        .max(display_width("Account"));
    let debit_width = journal
        .lines
        .iter()
        .filter(|line| JournalSide::try_from(line.side) == Ok(JournalSide::Debit))
        .map(|line| display_width(shown(&line.amount)))
        .max()
        .unwrap_or_default()
        .max(display_width("Debit"));
    let credit_width = journal
        .lines
        .iter()
        .filter(|line| JournalSide::try_from(line.side) == Ok(JournalSide::Credit))
        .map(|line| display_width(shown(&line.amount)))
        .max()
        .unwrap_or_default()
        .max(display_width("Credit"));

    let content_width = table_width.saturating_sub(COLUMN_SPACING * (COLUMN_COUNT - 1));
    let primary_width = 4_u16
        .saturating_add(account_width)
        .saturating_add(debit_width)
        .saturating_add(credit_width);
    let secondary_width = content_width.saturating_sub(primary_width);
    let source_width = secondary_width.min(18);
    let description_width = secondary_width.saturating_sub(source_width);

    [
        Constraint::Length(4),
        Constraint::Length(account_width),
        Constraint::Length(debit_width),
        Constraint::Length(credit_width),
        Constraint::Length(source_width),
        Constraint::Length(description_width),
    ]
}

pub(crate) fn render_journal(frame: &mut Frame, area: Rect, theme: &Theme, journal: &Journal) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    let is_balanced = journal
        .balance
        .as_ref()
        .filter(|balance| balance.currency == journal.currency)
        .and_then(|balance| money_from_proto(balance).ok())
        .is_some_and(|balance| balance.is_zero());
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
                shown(&journal.total_debit),
                shown(&journal.total_credit),
                shown(&journal.balance),
                lock_status
            ),
            status_style,
        ),
    ]);

    let rows = journal.lines.iter().map(|line| {
        let (debit, credit) = match JournalSide::try_from(line.side) {
            Ok(JournalSide::Debit) => (shown(&line.amount), ""),
            Ok(JournalSide::Credit) => ("", shown(&line.amount)),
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

    let table = Table::new(rows, journal_column_widths(journal, area.width))
        .header(
            Row::new(["#", "Account", "Debit", "Credit", "Source", "Description"])
                .style(theme.statusline),
        )
        .column_spacing(COLUMN_SPACING);

    let chunks =
        ratatui::layout::Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).split(area);
    frame.render_widget(Paragraph::new(summary), chunks[0]);
    frame.render_widget(table, chunks[1]);
}
