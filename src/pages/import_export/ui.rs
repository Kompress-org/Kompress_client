use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::import_export::data::ImportExportMode;
use crate::pages::import_export::state::{ImportExportButton, ImportExportPageState};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Table, Wrap},
    Frame,
};
use tui_pages::canvas::render_canvas;

pub fn render_import_export(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    page: &mut ImportExportPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let block = Block::default()
        .title(page.mode.title())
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
            Constraint::Length(8),
            Constraint::Min(8),
            Constraint::Length(5),
            Constraint::Length(3),
        ])
        .split(inner);

    let input_rect = render_canvas(f, chunks[0], &page.editor, theme);
    render_preview(f, chunks[1], theme, page);
    render_progress(f, chunks[2], theme, page);
    render_buttons(f, chunks[3], theme, page.mode, focus_query);

    if page.editor.mode() == tui_pages::canvas::AppMode::Ins {
        input_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    }
}

fn render_preview(f: &mut Frame, area: Rect, theme: &Theme, page: &ImportExportPageState) {
    let preview = &page.state.preview;
    let block = Block::default()
        .title(" CSV Preview ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if preview.headers.is_empty() {
        f.render_widget(
            Paragraph::new("No preview loaded.")
                .style(Style::default().fg(theme.secondary))
                .alignment(Alignment::Center),
            inner,
        );
        return;
    }

    let mut rows = Vec::new();
    rows.push(Row::new(
        preview
            .headers
            .iter()
            .map(|header| Cell::from(header.clone()))
            .collect::<Vec<_>>(),
    ));
    rows.push(Row::new(
        preview
            .mapped_headers
            .iter()
            .map(|header| Cell::from(format!("-> {}", header)))
            .collect::<Vec<_>>(),
    ));
    for row in &preview.rows {
        rows.push(Row::new(
            row.iter()
                .map(|value| Cell::from(value.clone()))
                .collect::<Vec<_>>(),
        ));
    }

    let widths = preview
        .headers
        .iter()
        .map(|_| Constraint::Min(12))
        .collect::<Vec<_>>();
    let table = Table::new(rows, widths)
        .style(Style::default().fg(theme.fg))
        .header(Row::new(vec![Cell::from("CSV headers, mapped headers, then rows")]));
    f.render_widget(table, inner);
}

fn render_progress(f: &mut Frame, area: Rect, theme: &Theme, page: &ImportExportPageState) {
    let progress = &page.state.progress;
    let status = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("Status: ", Style::default().fg(theme.secondary)),
            Span::styled(&page.state.status_message, Style::default().fg(theme.fg)),
        ]),
        Line::from(vec![
            Span::styled("Rows imported: ", Style::default().fg(theme.secondary)),
            Span::styled(progress.rows_imported.to_string(), Style::default().fg(theme.fg)),
            Span::raw("  "),
            Span::styled("Inserted ids: ", Style::default().fg(theme.secondary)),
            Span::styled(
                progress.inserted_ids_count.to_string(),
                Style::default().fg(theme.fg),
            ),
        ]),
        Line::from(vec![
            Span::styled("Last source id: ", Style::default().fg(theme.secondary)),
            Span::styled(&progress.last_source_primary_key, Style::default().fg(theme.fg)),
        ]),
        Line::from(vec![
            Span::styled("Last error: ", Style::default().fg(theme.secondary)),
            Span::styled(&progress.last_error, Style::default().fg(theme.fg)),
        ]),
    ])
    .wrap(Wrap { trim: true })
    .block(
        Block::default()
            .title(" Progress ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme.border)),
    );
    f.render_widget(status, area);
}

fn render_buttons(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    mode: ImportExportMode,
    focus_query: &FocusQuery,
) {
    let buttons: &[(ImportExportButton, &str)] = match mode {
        ImportExportMode::Import => &[
            (ImportExportButton::Preview, "Preview"),
            (ImportExportButton::Import, "Import"),
            (ImportExportButton::Cancel, "Cancel"),
        ],
        ImportExportMode::Export => &[
            (ImportExportButton::Export, "Export"),
            (ImportExportButton::Cancel, "Cancel"),
        ],
    };

    let percentage = (100 / buttons.len()) as u16;
    let constraints = buttons
        .iter()
        .map(|_| Constraint::Percentage(percentage))
        .collect::<Vec<_>>();
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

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
