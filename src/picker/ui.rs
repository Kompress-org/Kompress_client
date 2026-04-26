use crate::config::colors::themes::Theme;
use crate::picker::state::PickerData;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::{Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};

pub fn centered_picker_area(area: Rect) -> Rect {
    let width = (area.width.saturating_mul(88) / 100).max(24).min(area.width);
    let height = (area.height.saturating_mul(84) / 100).max(8).min(area.height);
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width, height)
}

pub fn render_picker(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    picker: &PickerData,
    focused: bool,
) {
    let border_style = if focused {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.border)
    };

    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .style(Style::default().bg(theme.bg));

    if let Some(title) = &picker.title {
        block = block.title(format!(" {} ", title));
    }

    let inner_area = block.inner(area);
    f.render_widget(block, area);

    if inner_area.height < 3 || inner_area.width < 8 {
        return;
    }

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(inner_area);

    render_picker_header(f, layout[0], theme, picker);
    render_picker_body(f, layout[1], theme, picker);
}

fn render_picker_header(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    picker: &PickerData,
) {
    let query_text = if picker.query.is_empty() {
        Span::styled(
            picker.query_placeholder.as_str(),
            Style::default().fg(theme.secondary),
        )
    } else {
        Span::styled(picker.query.as_str(), Style::default().fg(theme.fg))
    };

    let header_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(1), Constraint::Length(10)])
        .split(area);

    let query_paragraph = Paragraph::new(Line::from(vec![Span::raw(" "), query_text])).block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.border)),
    );
    f.render_widget(query_paragraph, header_chunks[0]);

    let counter_paragraph = Paragraph::new(picker.count_label())
        .alignment(Alignment::Right)
        .style(Style::default().fg(theme.secondary))
        .block(
            Block::default()
                .borders(Borders::BOTTOM)
                .border_style(Style::default().fg(theme.border)),
        );
    f.render_widget(counter_paragraph, header_chunks[1]);
}

fn render_picker_body(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    picker: &PickerData,
) {
    if area.width < 6 || area.height < 2 {
        return;
    }

    let body_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(48),
            Constraint::Length(1),
            Constraint::Percentage(52),
        ])
        .split(area);

    let list_area = body_chunks[0];
    let divider_area = body_chunks[1];
    let preview_area = body_chunks[2];

    f.render_widget(
        Block::default()
            .borders(Borders::LEFT)
            .border_style(Style::default().fg(theme.border)),
        divider_area,
    );

    render_picker_list(f, list_area, theme, picker);
    render_picker_preview(f, preview_area, theme, picker);
}

fn render_picker_list(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    picker: &PickerData,
) {
    let list_inner = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });
    if list_inner.width == 0 || list_inner.height == 0 {
        return;
    }

    if picker.entries.is_empty() {
        let empty = Paragraph::new("No entries")
            .style(Style::default().fg(theme.secondary))
            .wrap(Wrap { trim: false });
        f.render_widget(empty, list_inner);
        return;
    }

    let items: Vec<ListItem<'_>> = picker
        .entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let is_selected = picker.selected_index == Some(index);
            let text_style = if is_selected {
                Style::default()
                    .fg(theme.secondary)
                    .add_modifier(Modifier::UNDERLINED | Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg)
            };

            ListItem::new(Line::from(vec![
                Span::raw("  "),
                Span::styled(entry.label.as_str(), text_style),
            ]))
        })
        .collect();

    let mut list_state = ListState::default();
    list_state.select(picker.selected_index);
    let list = List::new(items).highlight_style(Style::default());
    f.render_stateful_widget(list, list_inner, &mut list_state);
}

fn render_picker_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    picker: &PickerData,
) {
    let preview_inner = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });
    if preview_inner.width == 0 || preview_inner.height == 0 {
        return;
    }

    let preview_text = picker
        .selected_entry()
        .filter(|entry| !entry.preview_lines.is_empty())
        .map(|entry| {
            Text::from(
                entry
                    .preview_lines
                    .iter()
                    .map(|line| {
                        Line::from(Span::styled(
                            line.clone(),
                            Style::default().fg(theme.fg),
                        ))
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .unwrap_or_else(|| {
            Text::from(Line::from(Span::styled(
                picker.empty_preview.as_str(),
                Style::default().fg(theme.secondary),
            )))
        });

    let preview = Paragraph::new(preview_text).wrap(Wrap { trim: false });
    f.render_widget(preview, preview_inner);
}
