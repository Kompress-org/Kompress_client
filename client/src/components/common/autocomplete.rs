// src/components/common/autocomplete.rs

use crate::config::colors::themes::Theme;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::{List, ListItem, ListState, StatefulWidget, Widget},
    Frame,
};

/// Renders a bordered list dropdown for autocomplete suggestions.
pub fn render_autocomplete_dropdown(
    f: &mut Frame,
    area: Rect, // The area where the dropdown should be rendered
    theme: &Theme,
    suggestions: &[String],
    selected_index: Option<usize>,
) {
    if suggestions.is_empty() {
        return; // Don't render if no suggestions
    }
    // --- Render Background ---
    struct GrayBackground;
    impl Widget for GrayBackground {
        fn render(self, area: Rect, buf: &mut Buffer) {
            buf.set_style(area, Style::default().bg(Color::DarkGray)); // Set background
        }
    }
    f.render_widget(GrayBackground, area);

    // --- Render Suggestions List (without block/border) ---
    let items: Vec<ListItem> = suggestions
        .iter()
        .map(|s| ListItem::new(s.as_str()).style(Style::default().fg(theme.fg))) // Set default text color
        .collect();

    let list = List::new(items)
        .highlight_style(
            Style::default()
                .add_modifier(Modifier::BOLD)
                .bg(theme.highlight)
                .fg(theme.bg),
        )
        .highlight_symbol("> "); // Symbol for selected item

    // Create a state for the list to handle selection highlighting
    let mut list_state = ListState::default();
    list_state.select(selected_index);

    f.render_stateful_widget(list, area, &mut list_state);
}

