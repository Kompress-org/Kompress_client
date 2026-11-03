use super::state::RatePage;
use crate::config::colors::themes::Theme;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    text::Line,
    widgets::{Paragraph, Wrap},
};
use tui_pages::canvas::{
    CanvasDisplayOptions, DataProvider, render_canvas_with_options,
    render_canvas_with_options_without_cursor,
};

pub fn render(frame: &mut Frame, area: Rect, page: &RatePage, theme: &Theme, focused: bool) {
    let height = (page.editor.data_provider().field_count() as u16)
        .saturating_add(2)
        .min(area.height / 2);
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(height),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .split(area);
    frame.render_widget(
        Paragraph::new(crate::tr!("rate-page-title")).style(theme.text),
        chunks[0],
    );
    let options = CanvasDisplayOptions {
        max_input_width: None,
        wrap_active_field: true,
        ..Default::default()
    };
    if focused {
        render_canvas_with_options(frame, chunks[1], &page.editor, &theme.styles, options);
    } else {
        render_canvas_with_options_without_cursor(
            frame,
            chunks[1],
            &page.editor,
            &theme.styles,
            options,
        );
    }
    let selection = page.editor.data_provider().selection();
    let status = if let Some(error) = &page.error {
        error.clone()
    } else if selection.is_ok_and(|selection| page.fresh(&selection)) {
        crate::tr!("rate-page-save-again")
    } else {
        crate::tr!("rate-page-help")
    };
    frame.render_widget(
        Paragraph::new(status)
            .style(theme.muted)
            .wrap(Wrap { trim: true }),
        chunks[2],
    );
    let lines: Vec<Line> = match &page.preview {
        Some(preview) => preview
            .lines
            .iter()
            .map(|line| Line::raw(line.clone()))
            .collect(),
        None => page
            .pending
            .iter()
            .map(|item| {
                Line::raw(format!(
                    "{}: {} {} → {}",
                    item.label, item.original.amount, item.original.currency, item.target_currency
                ))
            })
            .collect(),
    };
    frame.render_widget(
        Paragraph::new(lines)
            .style(theme.text)
            .wrap(Wrap { trim: true }),
        chunks[3],
    );
}
