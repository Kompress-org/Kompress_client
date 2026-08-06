use crate::config::colors::themes::Theme;
use common::proto::komp_ac::accounting::{Journal, JournalSide};
use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LedgerKey {
    pub profile_name: String,
    pub journal_id: i64,
}

impl LedgerKey {
    pub fn new(profile_name: impl Into<String>, journal_id: i64) -> Self {
        Self {
            profile_name: profile_name.into(),
            journal_id,
        }
    }
}

#[derive(Debug, Clone)]
pub enum LedgerViewState {
    Loaded(Journal),
    Error(String),
}

pub fn render_ledger_preview(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    key: &LedgerKey,
    state: Option<&LedgerViewState>,
    focused: bool,
) {
    let border_style = if focused {
        theme.border_active
    } else {
        theme.border
    };
    let title = match state {
        Some(LedgerViewState::Loaded(journal)) => {
            format!(" {} · #{} ", journal.journal_name, journal.id)
        }
        _ if key.journal_id > 0 => format!(" Ledger #{} ", key.journal_id),
        _ => " Ledger preview ".to_string(),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(title)
        .style(theme.app_bg);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    match state {
        Some(LedgerViewState::Loaded(journal)) => {
            render_journal(frame, inner, theme, journal);
        }
        Some(LedgerViewState::Error(error)) => {
            frame.render_widget(
                Paragraph::new(error.as_str())
                    .style(theme.error)
                    .wrap(Wrap { trim: false }),
                inner,
            );
        }
        None if key.journal_id <= 0 => {
            frame.render_widget(
                Paragraph::new("Select a ledger to display its journal lines.")
                    .style(theme.muted)
                    .wrap(Wrap { trim: false }),
                inner,
            );
        }
        None => {
            frame.render_widget(Paragraph::new("Loading ledger…").style(theme.muted), inner);
        }
    }
}

fn render_journal(frame: &mut Frame, area: Rect, theme: &Theme, journal: &Journal) {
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
            // TODO: Render the account code from account_segments once supported by the client.
            Cell::from(""),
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
