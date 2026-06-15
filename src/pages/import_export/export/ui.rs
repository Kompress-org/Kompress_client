use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::import_export::export::state::{ExportButton, ExportPageState};
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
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
            Constraint::Length(5),
            Constraint::Min(3),
            Constraint::Length(3),
        ])
        .split(inner);

    render_canvas(f, chunks[0], &page.editor, theme);
    render_status(f, chunks[1], theme, page);
    render_buttons(f, chunks[2], theme, focus_query);

    None
}

fn render_status(f: &mut Frame, area: Rect, theme: &Theme, page: &ExportPageState) {
    let status = Paragraph::new(vec![Line::from(vec![
        Span::styled("Status: ", Style::default().fg(theme.secondary)),
        Span::styled(&page.state.status_message, Style::default().fg(theme.fg)),
    ])])
    .wrap(Wrap { trim: true })
    .block(
        Block::default()
            .title(" Status ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme.border)),
    );
    f.render_widget(status, area);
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
