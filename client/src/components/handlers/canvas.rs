// src/components/handlers/canvas.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Rect, Margin},
    style::Style,
    text::Text,
    Frame,
};
use crate::config::colors::Theme;

pub struct CanvasState<'a> {
    pub content: Text<'a>,
    pub cursor_position: (u16, u16),
    pub scroll_offset: u16,
}

pub fn render_canvas(
    f: &mut Frame,
    area: Rect,
    state: &CanvasState,
    theme: &Theme,
    is_active: bool,
    is_edit_mode: bool,
    border_style: Style,
) {
    // Render the container block
    let container = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .style(Style::default().bg(theme.bg));

    f.render_widget(container, area);

    // Inner content area
    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    // Render the content
    let content = Paragraph::new(state.content.clone())
        .scroll((state.scroll_offset, 0));
    f.render_widget(content, inner_area);

    // Set cursor position if active
    if is_active && is_edit_mode {
        let cursor_x = inner_area.x + state.cursor_position.0;
        let cursor_y = inner_area.y + state.cursor_position.1;
        f.set_cursor_position((cursor_x, cursor_y));
    }
}
