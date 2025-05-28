// src/client/components/command_line.rs
use ratatui::{
    widgets::{Block, Paragraph},
    style::Style,
    layout::Rect,
    Frame,
};
use crate::config::colors::themes::Theme;
pub fn render_command_line(
    f: &mut Frame,
    area: Rect,
    input: &str,    // This is event_handler.command_input
    active: bool,   // This is event_handler.command_mode
    theme: &Theme,
    message: &str,  // This is event_handler.command_message
    // Palette-specific parameters are removed
) {
    // This function now only renders the normal command line.
    // The find_file_palette_active check in render_ui ensures this is called appropriately.

    if !active { // If not in normal command mode, render minimally or nothing
        let paragraph = Paragraph::new("")
            .block(Block::default().style(Style::default().bg(theme.bg)));
        f.render_widget(paragraph, area);
        return;
    }

    let prompt = ":";
    let display_text = if message.is_empty() || message == ":" {
        format!("{}{}", prompt, input)
    } else {
        if input.is_empty() { // If command was just executed, input is cleared, show message
            message.to_string()
        } else { // Show input and message
            format!("{}{} | {}", prompt, input, message)
        }
    };

    let style = Style::default().fg(theme.accent); // Style for active command line
    let paragraph = Paragraph::new(display_text)
        .block(Block::default().style(Style::default().bg(theme.bg)))
        .style(style);

    f.render_widget(paragraph, area);
}
