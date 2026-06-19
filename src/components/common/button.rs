use crate::config::colors::themes::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::Style,
    widgets::{Block, BorderType, Borders, Paragraph},
};

#[derive(Debug, Clone, Copy)]
pub struct ButtonOptions {
    pub border_type: BorderType,
}

impl Default for ButtonOptions {
    fn default() -> Self {
        Self {
            border_type: BorderType::Rounded,
        }
    }
}

pub fn button_style(theme: &Theme, focused: bool) -> Style {
    if focused {
        theme.button_active
    } else {
        theme.button
    }
}

pub fn render_button(
    f: &mut Frame,
    area: Rect,
    label: &str,
    focused: bool,
    theme: &Theme,
    options: ButtonOptions,
) {
    f.render_widget(
        Paragraph::new(label)
            .alignment(Alignment::Center)
            .style(button_style(theme, focused))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(options.border_type)
                    .border_style(theme.app_bg),
            ),
        area,
    );
}
