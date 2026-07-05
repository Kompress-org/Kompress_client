use crate::config::colors::themes::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    widgets::{Block, BorderType, Borders, Paragraph},
};

pub fn render_print_page(f: &mut Frame, area: Rect, theme: &Theme) {
    let block = Block::default()
        .title(format!(" {} ", crate::tr!("print-title")))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg);

    f.render_widget(Paragraph::new("").block(block), area);
}
