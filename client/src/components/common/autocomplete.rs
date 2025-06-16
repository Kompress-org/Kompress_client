// src/components/common/autocomplete.rs

use common::proto::multieko2::search::search_response::Hit;
use crate::config::colors::themes::Theme;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::{Block, List, ListItem, ListState},
    Frame,
};
use std::collections::HashMap;
use unicode_width::UnicodeWidthStr;

/// Converts a serde_json::Value into a displayable String.
/// Handles String, Number, and Bool variants. Returns an empty string for Null and others.
fn json_value_to_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        // Return an empty string for Null, Array, or Object so we can filter them out.
        _ => String::new(),
    }
}

/// Renders an opaque dropdown list for simple string-based suggestions.
/// This function remains unchanged.
pub fn render_autocomplete_dropdown(
    f: &mut Frame,
    input_rect: Rect,
    frame_area: Rect,
    theme: &Theme,
    suggestions: &[String],
    selected_index: Option<usize>,
) {
    if suggestions.is_empty() {
        return;
    }
    let max_suggestion_width =
        suggestions.iter().map(|s| s.width()).max().unwrap_or(0) as u16;
    let horizontal_padding: u16 = 2;
    let dropdown_width = (max_suggestion_width + horizontal_padding).max(10);
    let dropdown_height = (suggestions.len() as u16).min(5);

    let mut dropdown_area = Rect {
        x: input_rect.x,
        y: input_rect.y + 1,
        width: dropdown_width,
        height: dropdown_height,
    };

    if dropdown_area.bottom() > frame_area.height {
        dropdown_area.y = input_rect.y.saturating_sub(dropdown_height);
    }
    if dropdown_area.right() > frame_area.width {
        dropdown_area.x = frame_area.width.saturating_sub(dropdown_width);
    }
    dropdown_area.x = dropdown_area.x.max(0);
    dropdown_area.y = dropdown_area.y.max(0);

    let background_block =
        Block::default().style(Style::default().bg(Color::DarkGray));
    f.render_widget(background_block, dropdown_area);

    let items: Vec<ListItem> = suggestions
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let is_selected = selected_index == Some(i);
            let s_width = s.width() as u16;
            let padding_needed = dropdown_width.saturating_sub(s_width);
            let padded_s =
                format!("{}{}", s, " ".repeat(padding_needed as usize));

            ListItem::new(padded_s).style(if is_selected {
                Style::default()
                    .fg(theme.bg)
                    .bg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg).bg(Color::DarkGray)
            })
        })
        .collect();

    let list = List::new(items);
    let mut profile_list_state = ListState::default();
    profile_list_state.select(selected_index);

    f.render_stateful_widget(list, dropdown_area, &mut profile_list_state);
}

// --- MODIFIED FUNCTION FOR RICH SUGGESTIONS ---
/// Renders an opaque dropdown list for rich `Hit`-based suggestions.
/// Displays the value of the first meaningful column, followed by the Hit ID.
pub fn render_rich_autocomplete_dropdown(
    f: &mut Frame,
    input_rect: Rect,
    frame_area: Rect,
    theme: &Theme,
    suggestions: &[Hit],
    selected_index: Option<usize>,
) {
    if suggestions.is_empty() {
        return;
    }

    let display_names: Vec<String> = suggestions
        .iter()
        .map(|hit| {
            // Use serde_json::Value to handle mixed types (string, null, etc.)
            if let Ok(content_map) =
                serde_json::from_str::<HashMap<String, serde_json::Value>>(
                    &hit.content_json,
                )
            {
                // Define keys to ignore for a cleaner display
                const IGNORED_KEYS: &[&str] = &["id", "deleted", "created_at"];

                // Get keys, filter out ignored ones, and sort for consistency
                let mut keys: Vec<_> = content_map
                    .keys()
                    .filter(|k| !IGNORED_KEYS.contains(&k.as_str()))
                    .cloned()
                    .collect();
                keys.sort();

                // Get only the first non-empty value from the sorted keys
                let values: Vec<_> = keys
                    .iter()
                    .map(|key| {
                        content_map
                            .get(key)
                            .map(json_value_to_string)
                            .unwrap_or_default()
                    })
                    .filter(|s| !s.is_empty()) // Filter out null/empty values
                    .take(1) // Changed from take(2) to take(1)
                    .collect();

                let display_part = values.first().cloned().unwrap_or_default(); // Get the first value
                if display_part.is_empty() {
                    format!("ID: {}", hit.id)
                } else {
                    format!("{} | ID: {}", display_part, hit.id) // ID at the end
                }
            } else {
                format!("ID: {} (parse error)", hit.id)
            }
        })
        .collect();

    // --- Calculate Dropdown Size & Position ---
    let max_suggestion_width =
        display_names.iter().map(|s| s.width()).max().unwrap_or(0) as u16;
    let horizontal_padding: u16 = 2;
    let dropdown_width = (max_suggestion_width + horizontal_padding).max(10);
    let dropdown_height = (suggestions.len() as u16).min(5);

    let mut dropdown_area = Rect {
        x: input_rect.x,
        y: input_rect.y + 1,
        width: dropdown_width,
        height: dropdown_height,
    };

    // --- Clamping Logic ---
    if dropdown_area.bottom() > frame_area.height {
        dropdown_area.y = input_rect.y.saturating_sub(dropdown_height);
    }
    if dropdown_area.right() > frame_area.width {
        dropdown_area.x = frame_area.width.saturating_sub(dropdown_width);
    }
    dropdown_area.x = dropdown_area.x.max(0);
    dropdown_area.y = dropdown_area.y.max(0);

    // --- Rendering Logic ---
    let background_block =
        Block::default().style(Style::default().bg(Color::DarkGray));
    f.render_widget(background_block, dropdown_area);

    let items: Vec<ListItem> = display_names
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let is_selected = selected_index == Some(i);
            let s_width = s.width() as u16;
            let padding_needed = dropdown_width.saturating_sub(s_width);
            let padded_s =
                format!("{}{}", s, " ".repeat(padding_needed as usize));

            ListItem::new(padded_s).style(if is_selected {
                Style::default()
                    .fg(theme.bg)
                    .bg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg).bg(Color::DarkGray)
            })
        })
        .collect();

    let list = List::new(items);
    let mut list_state = ListState::default();
    list_state.select(selected_index);

    f.render_stateful_widget(list, dropdown_area, &mut list_state);
}
