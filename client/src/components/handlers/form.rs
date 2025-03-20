// src/components/handlers/form.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect, Margin, Alignment},
    style::Style,
    Frame,
};
use crate::config::colors::Theme;

pub fn render_form(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    total_count: u64,
    current_position: u64,
) -> (Rect, Rect) {
    // Create Adresar card
    let adresar_card = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .title(" Adresar ")
        .style(Style::default().bg(theme.bg).fg(theme.fg));

    f.render_widget(adresar_card, area);

    // Define the inner area for the form (inside the card)
    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    // Create a vertical layout for the entire form content
    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // For count and position
            Constraint::Min(1),    // For form fields
        ])
        .split(inner_area);

    // Render the count and position at the very top
    let count_position_text = format!("Total: {} | Current Position: {}", total_count, current_position);
    let count_position_paragraph = Paragraph::new(count_position_text)
        .style(Style::default().fg(theme.fg))
        .alignment(Alignment::Left);
    f.render_widget(count_position_paragraph, main_layout[0]);

    // Return label area and input area
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(main_layout[1]);

    (columns[0], columns[1])
}
