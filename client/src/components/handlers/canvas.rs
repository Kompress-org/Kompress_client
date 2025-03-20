// src/components/handlers/canvas.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect},
    style::Style,
    text::{Line, Span},
    Frame,
    prelude::Alignment,
};
use crate::config::colors::Theme;
use crate::ui::form::FormState;

pub fn render_canvas(
    f: &mut Frame,
    area: Rect,
    form_state: &FormState,
    fields: &[&str],
    current_field: &usize,
    inputs: &[&String],
    theme: &Theme,
    is_edit_mode: bool,
    total_count: u64,
    current_position: u64,
) {
    // Get canvas areas from form
    let (label_area, input_container_area) = super::form::render_form(
        f,
        area,
        theme,
        total_count,
        current_position
    );
    // Create input container with dynamic border
    let input_container = Block::default()
        .borders(Borders::ALL)
        .border_style(if is_edit_mode {
            if form_state.has_unsaved_changes {
                Style::default().fg(theme.warning)
            } else {
                Style::default().fg(theme.accent)
            }
        } else {
            Style::default().fg(theme.secondary)
        })
        .style(Style::default().bg(theme.bg));

    // Calculate input container dimensions
    let input_block_area = Rect {
        x: input_container_area.x,
        y: input_container_area.y,
        width: input_container_area.width,
        height: fields.len() as u16 + 2,
    };

    f.render_widget(&input_container, input_block_area);

    // Split input area into rows
    let input_area = input_container.inner(input_block_area);
    let input_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(1); fields.len()])
        .split(input_area);

    // Render labels
    for (i, field) in fields.iter().enumerate() {
        let label = Paragraph::new(Line::from(Span::styled(
            format!("{}:", field),
            Style::default().fg(theme.fg),
        )));
        f.render_widget(label, Rect {
            x: label_area.x,
            y: input_block_area.y + 1 + i as u16,
            width: label_area.width,
            height: 1,
        });
    }

    // Render input fields and cursor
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
            let cursor_x = input_rows[i].x + form_state.current_cursor_pos as u16;
            let cursor_y = input_rows[i].y;
            f.set_cursor_position((cursor_x, cursor_y));
        }
    }
}
