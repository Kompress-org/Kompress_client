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
use tui_pages::canvas::render_canvas;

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

    render_canvas(f, chunks[0], &page.editor, theme);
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

    let header = Row::new(
        preview
            .columns
            .iter()
            .map(|column| Cell::from(column.clone()))
            .collect::<Vec<_>>(),
    )
    .style(
        Style::default()
            .fg(theme.fg)
            .bg(theme.highlight_bg)
            .add_modifier(Modifier::BOLD),
    );
    let rows = preview
        .rows
        .iter()
        .map(|row| {
            Row::new(
                row.iter()
                    .map(|value| Cell::from(value.clone()))
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>();
    let widths = preview
        .columns
        .iter()
        .map(|_| Constraint::Min(12))
        .collect::<Vec<_>>();

    let table = Table::new(rows, widths)
        .header(header)
        .style(Style::default().fg(theme.fg));
    f.render_widget(table, inner);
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
