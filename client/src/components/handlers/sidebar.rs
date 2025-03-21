// src/components/handlers/sidebar.rs
use ratatui::{
    widgets::{Block, Borders, List, ListItem},
    layout::Rect,
    style::Style,
    text::Text,
    Frame,
};
use crate::config::colors::Theme;

pub fn render_sidebar(f: &mut Frame, area: Rect, theme: &Theme) {
    let sidebar_block = Block::default()
        .borders(Borders::RIGHT)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));

    let items = vec![
        ListItem::new(Text::from(" Navigation ")),
        ListItem::new(Text::from(" Search ")),
        ListItem::new(Text::from(" Settings ")),
    ];

    let list = List::new(items)
        .block(sidebar_block)
        .highlight_style(Style::default().fg(theme.highlight))
        .highlight_symbol(">>");

    f.render_widget(list, area);
}
