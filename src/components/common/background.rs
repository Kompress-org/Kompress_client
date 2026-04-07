// src/components/handlers/background.rs
use crate::config::colors::themes::Theme;
use ratatui::{layout::Rect, style::Style, widgets::Block, Frame};

pub fn render_background(f: &mut Frame, area: Rect, theme: &Theme) {
    let background = Block::default().style(Style::default().bg(theme.bg));

    f.render_widget(background, area);
}
