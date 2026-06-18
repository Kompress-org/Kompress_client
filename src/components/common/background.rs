// src/components/handlers/background.rs
use crate::config::colors::themes::Theme;
use ratatui::{Frame, layout::Rect, widgets::Block};

pub fn render_background(f: &mut Frame, area: Rect, theme: &Theme) {
    let background = Block::default().style(theme.app_bg);

    f.render_widget(background, area);
}
