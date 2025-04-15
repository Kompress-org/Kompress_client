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
use std::cmp::{min, max};

pub fn render_canvas(
    f: &mut Frame,
    area: Rect,
    form_state: &impl CanvasState,
    fields: &[&str],
    current_field_idx: &usize,
    inputs: &[&String],
    theme: &Theme,
    is_edit_mode: bool,
    is_highlight_mode: bool,
    is_linewise_highlight: bool,
    highlight_anchor: Option<(usize, usize)>,
) -> Option<Rect> {
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(area);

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

    let input_block = Rect {
        x: columns[1].x,
        y: columns[1].y,
        width: columns[1].width,
        height: fields.len() as u16 + 2,
    };

    f.render_widget(&input_container, input_block);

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
        let is_active = i == *current_field_idx;
        let current_cursor_pos = form_state.current_cursor_pos();
        let text = input.as_str();
        let text_len = text.chars().count();

        let line: Line;

        if is_highlight_mode && highlight_anchor.is_some() {
            let (anchor_field, anchor_char) = highlight_anchor.unwrap();
            let start_field = min(anchor_field, *current_field_idx);
            let end_field = max(anchor_field, *current_field_idx);

            let highlight_style = Style::default()
                .fg(theme.highlight)
                .bg(theme.highlight_bg)
                .add_modifier(Modifier::BOLD);
            let normal_style_in_highlight = Style::default().fg(theme.highlight);
            let normal_style_outside = Style::default().fg(theme.fg);

            if is_linewise_highlight {
                if i >= start_field && i <= end_field {
                    line = Line::from(Span::styled(text, highlight_style));
                } else {
                    line = Line::from(Span::styled(
                        text,
                        if is_active { normal_style_in_highlight } else { normal_style_outside }
                    ));
                }
            } else {
                let (start_char, end_char) = if anchor_field == *current_field_idx {
                    (min(anchor_char, current_cursor_pos), max(anchor_char, current_cursor_pos))
                } else if anchor_field < *current_field_idx {
                    (anchor_char, current_cursor_pos)
                } else {
                    (current_cursor_pos, anchor_char)
                };

                if i >= start_field && i <= end_field {
                    if start_field == end_field {
                        let safe_start = start_char.min(text_len);
                        let safe_end = end_char.min(text_len);
                        let before: String = text.chars().take(safe_start).collect();
                        let highlighted: String = text.chars().skip(safe_start).take(safe_end - safe_start).collect();
                        let after: String = text.chars().skip(safe_end).collect();
                        line = Line::from(vec![
                            Span::styled(before, normal_style_in_highlight),
                            Span::styled(highlighted, highlight_style),
                            Span::styled(after, normal_style_in_highlight),
                        ]);
                    } else if i == start_field {
                        let safe_start = start_char.min(text_len);
                        let before: String = text.chars().take(safe_start).collect();
                        let highlighted: String = text.chars().skip(safe_start).collect();
                        line = Line::from(vec![
                            Span::styled(before, normal_style_in_highlight),
                            Span::styled(highlighted, highlight_style),
                        ]);
                    } else if i == end_field {
                        let safe_end = end_char.min(text_len);
                        let highlighted: String = text.chars().take(safe_end).collect();
                        let after: String = text.chars().skip(safe_end).collect();
                        line = Line::from(vec![
                            Span::styled(highlighted, highlight_style),
                            Span::styled(after, normal_style_in_highlight),
                        ]);
                    } else {
                        line = Line::from(Span::styled(text, highlight_style));
                    }
                } else {
                    line = Line::from(Span::styled(
                        text,
                        if is_active { normal_style_in_highlight } else { normal_style_outside }
                    ));
                }
            }
        } else {
            line = Line::from(Span::styled(
                text,
                if is_active { Style::default().fg(theme.highlight) } else { Style::default().fg(theme.fg) }
            ));
        };

        let input_display = Paragraph::new(line).alignment(Alignment::Left);
        f.render_widget(input_display, input_rows[i]);

        if is_active {
            active_field_input_rect = Some(input_rows[i]);
            let cursor_x = input_rows[i].x + form_state.current_cursor_pos() as u16;
            let cursor_y = input_rows[i].y;
            f.set_cursor_position((cursor_x, cursor_y));
        }
    }

    active_field_input_rect
}
