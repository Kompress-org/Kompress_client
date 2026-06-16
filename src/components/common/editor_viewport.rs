use crate::config::colors::themes::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use tui_pages::canvas::{DataProvider, FormEditor};

pub fn render_editor_viewport<D: DataProvider>(
    f: &mut Frame,
    area: Rect,
    editor: &FormEditor<D>,
    theme: &Theme,
    title: &str,
    focused: bool,
) -> Option<Rect> {
    let field_count = editor.data_provider().field_count();
    let current = editor.current_field().min(field_count.saturating_sub(1));
    let border_color = if focused {
        theme.highlight
    } else {
        theme.secondary
    };
    let title_text = if field_count == 0 {
        title.to_string()
    } else {
        format!(" {} {}/{} ", title, current + 1, field_count)
    };
    let block = Block::default()
        .title(Span::styled(
            title_text,
            if focused {
                Style::default()
                    .fg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg)
            },
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if field_count == 0 || inner.height == 0 || inner.width == 0 {
        return None;
    }

    let visible_rows = inner.height as usize;
    let half_window = visible_rows / 2;
    let mut start = current.saturating_sub(half_window);
    if start + visible_rows > field_count {
        start = field_count.saturating_sub(visible_rows);
    }
    let end = (start + visible_rows).min(field_count);

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(34), Constraint::Percentage(66)])
        .split(inner);
    let label_area = columns[0];
    let input_area = columns[1];

    let row_count = end.saturating_sub(start);
    if row_count == 0 {
        return None;
    }

    let label_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(1); row_count])
        .split(label_area);
    let input_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(1); row_count])
        .split(input_area);

    let mut active_rect = None;
    for (row, field_index) in (start..end).enumerate() {
        let is_active = field_index == current;
        let label_style = if is_active && focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg)
        };
        let input_style = if is_active && focused {
            Style::default()
                .fg(theme.bg)
                .bg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg)
        };

        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!("{}:", editor.data_provider().field_name(field_index)),
                label_style,
            )))
            .alignment(Alignment::Left),
            label_rows[row],
        );
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                clipped_value(
                    &editor.display_text_for_field(field_index),
                    input_rows[row].width,
                ),
                input_style,
            )))
            .alignment(Alignment::Left),
            input_rows[row],
        );

        if is_active {
            active_rect = Some(input_rows[row]);
        }
    }

    if focused {
        if let Some(rect) = active_rect {
            let cursor_col = editor.display_cursor_position() as u16;
            let cursor_x = rect
                .x
                .saturating_add(cursor_col.min(rect.width.saturating_sub(1)));
            f.set_cursor_position((cursor_x, rect.y));
        }
    }

    active_rect
}

fn clipped_value(value: &str, width: u16) -> String {
    let width = width as usize;
    if width == 0 {
        return String::new();
    }

    let mut out = String::new();
    for ch in value.chars().take(width) {
        out.push(ch);
    }
    out
}
