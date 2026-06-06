use crate::config::colors::themes::Theme;
use crate::state::app::state::CommandBarState;
use tui_pages::canvas::TextInput;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    text::Line,
    widgets::{Block, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

pub fn render_command_line(
    f: &mut Frame,
    area: Rect,
    input: &mut CommandBarState,
    active: bool,
    theme: &Theme,
    message: &str,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    if !active {
        let paragraph = Paragraph::new(message.to_string())
            .block(Block::default().style(Style::default().bg(theme.bg)))
            .style(Style::default().fg(theme.fg));
        f.render_widget(paragraph, area);
        return;
    }

    let message_text = if message.is_empty() {
        None
    } else {
        Some(format!("| {message}"))
    };
    let message_width = message_text
        .as_deref()
        .map(UnicodeWidthStr::width)
        .unwrap_or(0)
        .min((area.width as usize) / 2);

    let sections = if message_width > 0 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(1), Constraint::Length(message_width as u16)])
            .split(area)
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(1)])
            .split(area)
    };

    let input_section = sections[0];
    let prompt_and_input = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(input_section);

    f.render_widget(
        Paragraph::new(Line::from(":")).style(Style::default().fg(theme.accent)),
        prompt_and_input[0],
    );

    if prompt_and_input[1].width > 0 {
        let widget = TextInput::default()
            .block(Block::default())
            .style(Style::default().fg(theme.accent).bg(theme.bg));
        f.render_stateful_widget(widget, prompt_and_input[1], input.input_mut());

        let (cx, cy) = input.input().cursor(prompt_and_input[1], None);
        f.set_cursor_position((cx, cy));
    }

    if let Some(message_text) = message_text {
        let paragraph = Paragraph::new(message_text)
            .block(Block::default().style(Style::default().bg(theme.bg)))
            .style(Style::default().fg(theme.fg));
        f.render_widget(paragraph, sections[1]);
    }
}
