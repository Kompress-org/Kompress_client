// src/components/handlers/canvas.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect},
    style::{Style, Modifier},
    text::{Line, Span},
    Frame,
    prelude::Alignment,
};
use crate::config::colors::themes::Theme;
use crate::state::pages::canvas_state::CanvasState;

pub fn render_canvas(
    f: &mut Frame,
    area: Rect,
    form_state: &impl CanvasState,
    fields: &[&str],
    current_field: &usize,
    inputs: &[&String],
    theme: &Theme,
    is_edit_mode: bool,
    is_highlight_mode: bool,
    highlight_anchor: Option<(usize, usize)>,
) -> Option<Rect> {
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
        let current_cursor_pos = form_state.current_cursor_pos();

        let line = if is_highlight_mode && highlight_anchor.is_some() {
            let (anchor_field, anchor_char) = highlight_anchor.unwrap();

            if i == anchor_field && i == *current_field { // Highlight within the same field
                let start = anchor_char.min(current_cursor_pos);
                let end = anchor_char.max(current_cursor_pos);
                let text = input.as_str();
                let len = text.chars().count();

                // Ensure start and end are within bounds
                let safe_start = start.min(len);
                let safe_end = end.min(len);

                let before: String = text.chars().take(safe_start).collect();
                let highlighted: String = text.chars().skip(safe_start).take(safe_end - safe_start).collect();
                let after: String = text.chars().skip(safe_end).collect();

                Line::from(vec![
                    Span::styled(before, Style::default().fg(theme.fg)),
                    Span::styled(
                        highlighted,
                        Style::default().fg(theme.highlight).bg(theme.highlight_bg).add_modifier(Modifier::BOLD)
                    ),
                    Span::styled(after, Style::default().fg(theme.fg)),
                ])
            } else {
                // Field is not the anchor or not the current field during highlight
                // Render normally for now (could extend to multi-line later)
                Line::from(Span::styled(input.as_str(), Style::default().fg(theme.fg)))
            }
        } else {
            // Not in highlight mode, render normally
            Line::from(Span::styled(
                input.as_str(),
                if is_active { Style::default().fg(theme.highlight) } else { Style::default().fg(theme.fg) }
            ))
        };

        let input_display = Paragraph::new(line)
            .alignment(Alignment::Left);
        f.render_widget(input_display, input_rows[i]);

        if is_active {
            active_field_input_rect = Some(input_rows[i]);
            // Cursor position calculation remains the same
            let cursor_x = input_rows[i].x + current_cursor_pos as u16;
            let cursor_y = input_rows[i].y;
            f.set_cursor_position((cursor_x, cursor_y));
        }
    }

    active_field_input_rect
}
