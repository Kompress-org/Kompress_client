// src/components/handlers/canvas.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect},
    style::Style,
    text::{Line, Span},
    Frame,
    prelude::Alignment,
};
use crate::config::colors::themes::Theme;
use crate::state::canvas_state::CanvasState;
use crate::components::common::autocomplete;

pub fn render_canvas(
    f: &mut Frame,
    area: Rect,
    form_state: &impl CanvasState,
    fields: &[&str],
    current_field: &usize,
    inputs: &[&String],
    theme: &Theme,
    is_edit_mode: bool,
) {
    // Split area into columns
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(area);

    // Input container styling
    let border_style = if form_state.has_unsaved_changes() {
        Style::default().fg(theme.warning)
    } else if is_edit_mode {
        Style::default().fg(theme.accent)
    } else {
        Style::default().fg(theme.secondary)
    };
    let input_container = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .style(Style::default().bg(theme.bg));

    // Input block dimensions
    let input_block = Rect {
        x: columns[1].x,
        y: columns[1].y,
        width: columns[1].width,
        height: fields.len() as u16 + 2,
    };

    f.render_widget(&input_container, input_block);

    // Input rows layout
    let input_area = input_container.inner(input_block);
    let input_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(1); fields.len()])
        .split(input_area);

    let mut active_field_input_rect = None;

    // Render labels
    for (i, field) in fields.iter().enumerate() {
        let label = Paragraph::new(Line::from(Span::styled(
            format!("{}:", field),
            Style::default().fg(theme.fg)),
        ));
        f.render_widget(label, Rect {
            x: columns[0].x,
            y: input_block.y + 1 + i as u16,
            width: columns[0].width,
            height: 1,
        });
    }

    // Render inputs and cursor
    for (i, input) in inputs.iter().enumerate() {
        let is_active = i == *current_field;
        let input_display = Paragraph::new(input.as_str())
            .alignment(Alignment::Left)
            .style(if is_active {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.fg)
            });

        f.render_widget(input_display, input_rows[i]);

        if is_active {
            active_field_input_rect = Some(input_rows[i]);
            let cursor_x = input_rows[i].x + form_state.current_cursor_pos() as u16;
            let cursor_y = input_rows[i].y;
            f.set_cursor_position((cursor_x, cursor_y));
        }
    }

    // --- Render Autocomplete Dropdown (if applicable) ---
    if let Some(suggestions) = form_state.get_suggestions() {
        if !suggestions.is_empty() {
            if let Some(input_rect) = active_field_input_rect {
                let selected_index = form_state.get_selected_suggestion_index();

                // --- Calculate Compact Dropdown Size ---
                let max_suggestion_width = suggestions.iter().map(|s| s.len()).max().unwrap_or(0) as u16;
                let dropdown_width = max_suggestion_width.max(10); // Use longest suggestion width, min 10
                let dropdown_height = (suggestions.len() as u16).min(5); // Height matches suggestion count, max 5
                // --- End Size Calculation ---
                let dropdown_area = Rect {
                    x: input_rect.x,
                    y: input_rect.y + 1,
                    width: dropdown_width,
                    height: dropdown_height,
                };

                // Ensure dropdown doesn't go off screen (simple vertical check)
                let screen_height = f.size().height;
                let clamped_dropdown_area = if dropdown_area.bottom() > screen_height {
                    Rect::new(dropdown_area.x, dropdown_area.y.saturating_sub(dropdown_height + 1), dropdown_area.width, dropdown_area.height)
                } else {
                    dropdown_area
                };

                autocomplete::render_autocomplete_dropdown(f, clamped_dropdown_area, theme, suggestions, selected_index);
            }
        }
    }
}
