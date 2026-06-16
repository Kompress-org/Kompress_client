use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::import_export::export::state::{ExportButton, ExportPageState};
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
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
    render_data(f, chunks[1], theme, page);
    render_buttons(f, chunks[2], theme, focus_query);

    None
}

/// Draws an Excel-like spreadsheet grid that previews what will be exported:
/// the actual columns and rows fetched from the target table.
fn render_data(f: &mut Frame, area: Rect, theme: &Theme, page: &ExportPageState) {
    let preview = &page.preview;
    let title = if preview.error.is_some() {
        " Data ".to_string()
    } else if !preview.loaded {
        " Data — loading… ".to_string()
    } else if preview.rows.len() as u64 == preview.total_rows {
        format!(" Data — {} row(s) ", preview.total_rows)
    } else {
        format!(
            " Data — {} of {} row(s) ",
            preview.rows.len(),
            preview.total_rows
        )
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if inner.width < 4 || inner.height < 1 {
        return;
    }

    if let Some(error) = &preview.error {
        let message = Paragraph::new(error.as_str())
            .style(Style::default().fg(theme.warning))
            .wrap(Wrap { trim: true });
        f.render_widget(message, inner);
        return;
    }

    if preview.columns.is_empty() {
        let note = if preview.loaded {
            "No exportable columns."
        } else {
            "Loading export preview…"
        };
        f.render_widget(
            Paragraph::new(note).style(Style::default().fg(theme.secondary)),
            inner,
        );
        return;
    }

    let header_style = Style::default()
        .fg(theme.fg)
        .bg(theme.highlight_bg)
        .add_modifier(Modifier::BOLD);
    let cell_style = Style::default().fg(theme.fg);
    let border_style = Style::default().fg(theme.border);

    // One visual row is 2 cells tall (top gridline + content). Reserve the
    // first for the column-name header and show as many data rows as fit.
    let row_height = 2u16;
    let visual_rows = (inner.height / row_height).max(1) as usize;
    let visible_data_rows = visual_rows.saturating_sub(1).min(preview.rows.len());
    let grid_rows = 1 + visible_data_rows;

    // Row-number gutter sized to the largest visible row number, then one
    // equal-width column per exported field.
    let gutter = (visible_data_rows.to_string().len() as u16 + 2).max(3);
    let mut column_constraints = Vec::with_capacity(preview.columns.len() + 1);
    column_constraints.push(Constraint::Length(gutter));
    for _ in &preview.columns {
        column_constraints.push(Constraint::Min(6));
    }

    let row_constraints = vec![Constraint::Length(row_height); grid_rows];
    let row_areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints(row_constraints)
        .split(inner);

    for (r, row_area) in row_areas.iter().enumerate() {
        let cell_areas = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(column_constraints.as_slice())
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
                (preview.columns[c - 1].clone(), header_style)
            } else if c == 0 {
                (r.to_string(), header_style)
            } else {
                (
                    preview.rows[r - 1].get(c - 1).cloned().unwrap_or_default(),
                    cell_style,
                )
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

#[cfg(test)]
mod render_tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn render_data_does_not_panic_at_many_sizes() {
        use crate::pages::import_export::export::data::ExportPreview;

        let theme = Theme::dark();
        let mut page = ExportPageState::new("n".to_string(), "n1".to_string());

        let loaded = ExportPreview {
            loaded: true,
            columns: vec!["a".into(), "b".into(), "c".into()],
            rows: vec![
                vec!["1".into(), "two".into(), "iii".into()],
                vec!["x".into(), "y".into()],
            ],
            total_rows: 2,
            error: None,
        };
        let errored = ExportPreview {
            loaded: true,
            error: Some("boom".into()),
            ..Default::default()
        };

        for preview in [ExportPreview::default(), loaded, errored] {
            page.preview = preview;
            for w in [0u16, 1, 3, 8, 20, 60, 200] {
                for h in [0u16, 1, 2, 3, 5, 30] {
                    let backend = TestBackend::new(w.max(1), h.max(1));
                    let mut terminal = Terminal::new(backend).unwrap();
                    terminal
                        .draw(|f| {
                            let area = Rect::new(0, 0, w, h);
                            render_data(f, area, &theme, &page);
                        })
                        .unwrap();
                }
            }
        }
    }
}
