use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::import_export::export::state::{ExportButton, ExportPageState};
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Table},
};
use tui_pages::canvas::{DefaultCanvasTheme, render_canvas};
use unicode_width::UnicodeWidthStr;

pub fn render_export(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    page: &mut ExportPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let block = Block::default()
        .title(" Export ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6),
            Constraint::Min(3),
            Constraint::Length(3),
        ])
        .split(inner);

    render_canvas(f, chunks[0], &page.editor, &DefaultCanvasTheme);
    render_data(f, chunks[1], theme, page);
    render_buttons(f, chunks[2], theme, focus_query);

    None
}

fn render_data(f: &mut Frame, area: Rect, theme: &Theme, page: &ExportPageState) {
    let preview = &page.state.preview;
    let block = Block::default()
        .title(" Data ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if inner.width < 8 || inner.height < 2 {
        return;
    }

    if preview.columns.is_empty() {
        f.render_widget(
            Paragraph::new("No export data loaded.")
                .style(Style::default().fg(theme.secondary))
                .alignment(Alignment::Center),
            inner,
        );
        return;
    }

    let mut rows = Vec::new();
    let header_values = if preview.table_headers.is_empty() {
        &preview.columns
    } else {
        rows.push(header_row(&preview.columns, theme));
        &preview.table_headers
    };
    let header = header_row(header_values, theme);
    rows.extend(
        preview
            .rows
            .iter()
            .map(|row| {
                Row::new(
                    row.iter()
                        .map(|value| Cell::from(value.clone()))
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>(),
    );
    let widths = export_table_widths(
        &preview.columns,
        &preview.table_headers,
        &preview.rows,
        inner.width,
    );

    let table = Table::new(rows, widths)
        .header(header)
        .style(Style::default().fg(theme.fg));
    f.render_widget(table, inner);
}

fn header_row(values: &[String], theme: &Theme) -> Row<'static> {
    Row::new(
        values
            .iter()
            .map(|value| Cell::from(value.clone()))
            .collect::<Vec<_>>(),
    )
    .style(
        Style::default()
            .fg(theme.fg)
            .bg(theme.highlight_bg)
            .add_modifier(Modifier::BOLD),
    )
}

fn export_table_widths(
    columns: &[String],
    table_headers: &[String],
    rows: &[Vec<String>],
    available_width: u16,
) -> Vec<Constraint> {
    const MIN_CELL_WIDTH: u16 = 8;
    const MAX_CELL_WIDTH: u16 = 32;
    const CELL_PADDING: u16 = 2;

    if columns.is_empty() {
        return Vec::new();
    }

    let mut widths = columns
        .iter()
        .enumerate()
        .map(|(column_index, column)| {
            let content_width = rows
                .iter()
                .filter_map(|row| row.get(column_index))
                .map(|value| UnicodeWidthStr::width(value.as_str()) as u16)
                .chain(std::iter::once(
                    UnicodeWidthStr::width(column.as_str()) as u16
                ))
                .chain(
                    table_headers
                        .get(column_index)
                        .map(|table| UnicodeWidthStr::width(table.as_str()) as u16),
                )
                .max()
                .unwrap_or(MIN_CELL_WIDTH);

            content_width
                .saturating_add(CELL_PADDING)
                .clamp(MIN_CELL_WIDTH, MAX_CELL_WIDTH)
        })
        .collect::<Vec<_>>();

    let total_width = widths.iter().copied().sum::<u16>();
    if total_width > available_width {
        let minimum_total = MIN_CELL_WIDTH.saturating_mul(widths.len() as u16);
        if available_width <= minimum_total {
            widths.fill(MIN_CELL_WIDTH);
        } else {
            let shrinkable_total = total_width.saturating_sub(minimum_total);
            let target_shrink = total_width.saturating_sub(available_width);
            for width in &mut widths {
                let shrinkable = width.saturating_sub(MIN_CELL_WIDTH);
                let shrink = ((shrinkable as u32 * target_shrink as u32)
                    / shrinkable_total.max(1) as u32) as u16;
                *width = width.saturating_sub(shrink).max(MIN_CELL_WIDTH);
            }
        }
    }

    widths.into_iter().map(Constraint::Length).collect()
}

fn render_buttons(f: &mut Frame, area: Rect, theme: &Theme, focus_query: &FocusQuery) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);
    let buttons = [
        (ExportButton::Export, "Export"),
        (ExportButton::Cancel, "Cancel"),
    ];

    for (index, (button, label)) in buttons.iter().enumerate() {
        let focused = focus_query.is_focused(&FocusTarget::Button(button.index()));
        let style = if focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg)
        };
        f.render_widget(
            Paragraph::new(*label)
                .style(style)
                .alignment(Alignment::Center)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_type(BorderType::Plain)
                        .border_style(if focused {
                            Style::default().fg(theme.accent)
                        } else {
                            Style::default().fg(theme.border)
                        }),
                ),
            chunks[index],
        );
    }
}
