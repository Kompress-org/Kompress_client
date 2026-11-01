// src/pages/keybindings/ui.rs

use super::KeybindingsPageState;
use super::report::{Entry, KeybindingsReport, Origin, Row as ReportRow};
use super::state::KEYBINDINGS_SECTION;
use crate::components::Pane;
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table, Wrap},
};

const DETAIL_HEIGHT: u16 = 4;
const MIN_HEIGHT_FOR_DETAILS: u16 = 16;
const MIN_WIDTH_FOR_ONE_LINE_SUMMARY: u16 = 72;
const KEYS_WIDTH: u16 = 34;
const ORIGIN_WIDTH: u16 = 12;

pub fn render_keybindings(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    report: &KeybindingsReport,
    state: &mut KeybindingsPageState,
    focus_query: &FocusQuery,
) {
    if let Some(FocusTarget::SectionItem { section, item }) = focus_query.current
        && section == KEYBINDINGS_SECTION
    {
        state.item = item;
    }
    let selected = report.entry_index(state.item);
    // Keep the group's heading on screen when moving onto its first row.
    if let Some(index) = selected.filter(|index| *index == 1) {
        *state.table.offset_mut() = index - 1;
    }
    state.table.select(selected);

    // A short terminal gives the room to the list; a narrow one wraps the summary.
    let detail_height = if area.height < MIN_HEIGHT_FOR_DETAILS { 0 } else { DETAIL_HEIGHT };
    let summary_height = if area.width < MIN_WIDTH_FOR_ONE_LINE_SUMMARY { 2 } else { 1 };
    let [summary_area, table_area, detail_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(summary_height), Constraint::Min(3), Constraint::Length(detail_height)])
        .areas(area);

    f.render_widget(Paragraph::new(summary_line(theme, report)).wrap(Wrap { trim: true }), summary_area);

    let rows = report.entries.iter().map(|entry| match entry {
        Entry::Heading { title, count } => Row::new(vec![
            Cell::from(format!("{title} ({count})")).style(theme.text.add_modifier(Modifier::BOLD)),
        ]),
        Entry::Row(row) => Row::new(vec![
            Cell::from(format!("  {}", row.name)),
            Cell::from(row.keys.clone()),
            Cell::from(origin_label(row.origin)).style(origin_style(theme, row.origin)),
        ]),
    });
    let header = Row::new(vec![
        crate::tr!("keybindings-page-column-function"),
        crate::tr!("keybindings-page-column-keys"),
        crate::tr!("keybindings-page-column-source"),
    ])
    .style(theme.muted);
    let table = Table::new(
        rows,
        [Constraint::Min(20), Constraint::Length(KEYS_WIDTH), Constraint::Length(ORIGIN_WIDTH)],
    )
    .header(header)
    .column_spacing(2)
    .row_highlight_style(theme.selection)
    .block(Pane::new(crate::tr!("keybindings-page-title")).focused(true).block(theme));
    f.render_stateful_widget(table, table_area, &mut state.table);

    if detail_height == 0 {
        return;
    }
    let detail = selected.and_then(|index| match &report.entries[index] {
        Entry::Row(row) => Some(row),
        Entry::Heading { .. } => None,
    });
    let widget = Paragraph::new(detail.map_or_else(Vec::new, detail_lines))
        .style(theme.text)
        .wrap(Wrap { trim: true })
        .block(Pane::new(crate::tr!("keybindings-page-details")).block(theme));
    f.render_widget(widget, detail_area);
}

fn summary_line(theme: &Theme, report: &KeybindingsReport) -> Line<'static> {
    let (problems, style) = if report.problems == 0 {
        (crate::tr!("keybindings-page-no-problems"), theme.success)
    } else {
        (crate::tr!("keybindings-page-problem-count", "count" => report.problems), theme.error)
    };
    Line::from(vec![
        Span::styled(format!(" {problems}"), style),
        Span::styled(
            format!(
                "  ·  {}",
                crate::tr!(
                    "keybindings-page-summary",
                    "preset" => report.preset,
                    "bindings" => report.bindings,
                    "notes" => report.notes
                )
            ),
            theme.muted,
        ),
    ])
}

fn detail_lines(row: &ReportRow) -> Vec<Line<'_>> {
    vec![
        Line::from(row.keys.as_str()),
        Line::from(if row.detail.is_empty() { row.name.as_str() } else { row.detail.as_str() }),
    ]
    .into_iter()
    .filter(|line| line.width() > 0)
    .collect()
}

fn origin_label(origin: Origin) -> String {
    crate::tr!(match origin {
        Origin::Problem => "keybindings-page-source-problem",
        Origin::Note => "keybindings-page-source-note",
        Origin::Default => "keybindings-page-source-default",
        Origin::Config => "keybindings-page-source-config",
    })
}

fn origin_style(theme: &Theme, origin: Origin) -> Style {
    match origin {
        Origin::Problem => theme.error,
        Origin::Note => theme.warning,
        Origin::Default => theme.muted,
        Origin::Config => theme.success,
    }
}
