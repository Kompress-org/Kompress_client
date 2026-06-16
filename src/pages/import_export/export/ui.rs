use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::import_export::export::state::{ExportButton, ExportPageState};
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, BorderType, Borders, Paragraph},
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

/// Draws an Excel-like spreadsheet grid in place of the old status box,
/// showing the export target (profile, table and destination file).
fn render_data(f: &mut Frame, area: Rect, theme: &Theme, page: &ExportPageState) {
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

    // The rows we are exporting: a key/value preview of the export target.
    let filename = page.state.export_filename();
    let path = if page.state.export_directory.trim().is_empty() {
        dirs::download_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("komp_ac_exports")
            .display()
            .to_string()
    } else {
        page.state.export_directory.trim().to_string()
    };
    let data_rows: [[String; 2]; 4] = [
        ["Profile".to_string(), page.state.target_profile.clone()],
        ["Table".to_string(), page.state.target_table.clone()],
        ["Path".to_string(), path],
        ["Filename".to_string(), filename],
    ];
    let column_letters = ["A", "B"];

    let header_style = Style::default()
        .fg(theme.fg)
        .bg(theme.highlight_bg)
        .add_modifier(Modifier::BOLD);
    let cell_style = Style::default().fg(theme.fg);
    let border_style = Style::default().fg(theme.border);

    // Row-number gutter, then one column per exported field.
    let column_constraints = [
        Constraint::Length(5),
        Constraint::Length(18),
        Constraint::Min(8),
    ];

    // Header row + data rows, padded with blank rows to fill the panel.
    let row_height = 2u16;
    let total_rows = (inner.height / row_height).max(1) as usize;
    let row_constraints = vec![Constraint::Length(row_height); total_rows];
    let row_areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints(row_constraints)
        .split(inner);

    for (r, row_area) in row_areas.iter().enumerate() {
        let cell_areas = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(column_constraints)
            .split(*row_area);

        for (c, cell_area) in cell_areas.iter().enumerate() {
            // Single internal gridlines; the outer block supplies the perimeter.
            let mut borders = Borders::NONE;
            if r > 0 {
                borders |= Borders::TOP;
            }
            if c > 0 {
                borders |= Borders::LEFT;
            }

            let (text, style) = if r == 0 && c == 0 {
                (String::new(), header_style)
            } else if r == 0 {
                (column_letters[c - 1].to_string(), header_style)
            } else if c == 0 {
                (r.to_string(), header_style)
            } else if r - 1 < data_rows.len() {
                (data_rows[r - 1][c - 1].clone(), cell_style)
            } else {
                (String::new(), cell_style)
            };

            let cell = Paragraph::new(text).style(style).block(
                Block::default()
                    .borders(borders)
                    .border_style(border_style),
            );
            f.render_widget(cell, *cell_area);
        }
    }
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
