// src/fullscreen_pane/ui.rs

use crate::config::colors::themes::Theme;
use ratatui::{
    layout::{Alignment, Margin},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem},
    Frame,
};

pub fn render_fullscreen_pane<'a, T>(
    f: &mut Frame,
    area: ratatui::layout::Rect,
    theme: &Theme,
    title: &str,
    items: &'a [T],
    list_state: &mut ratatui::widgets::ListState,
) where
    T: std::fmt::Display,
{
    let block = Block::default()
        .title(format!(" {} ", title))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.highlight))
        .style(Style::default().bg(theme.bg));

    f.render_widget(block, area);

    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    if items.is_empty() {
        let empty = ListItem::new(Line::from(Span::styled("  (empty)", theme.secondary)));
        f.render_widget(List::new([empty]), inner_area);
        return;
    }

    let list_items: Vec<ListItem<'_>> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let is_selected = list_state.selected() == Some(idx);
            let prefix = if is_selected { "> " } else { "  " };
            let style = if is_selected {
                Style::default()
                    .fg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg)
            };
            ListItem::new(Line::from(vec![
                Span::raw(prefix),
                Span::styled(item.to_string(), style),
            ]))
        })
        .collect();

    let list = List::new(list_items)
        .highlight_style(
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::REVERSED),
        )
        .highlight_symbol("> ");

    f.render_stateful_widget(list, inner_area, list_state);
}
