// src/components/handlers/sidebar.rs
use ratatui::{
    widgets::{Block, List, ListItem},
    layout::{Rect, Direction, Layout, Constraint},
    style::Style,
    text::Text,
    Frame,
};
use crate::config::colors::Theme;
use common::proto::multieko2::table_definition::{ProfileTreeResponse, profile_tree_response::Profile};
use ratatui::text::{Span, Line};

const SIDEBAR_WIDTH: u16 = 16;

pub fn calculate_sidebar_layout(show_sidebar: bool, main_content_area: Rect) -> (Option<Rect>, Rect) {
    if show_sidebar {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(SIDEBAR_WIDTH),
                Constraint::Min(0),
            ])
            .split(main_content_area);
        (Some(chunks[0]), chunks[1])
    } else {
        (None, main_content_area)
    }
}

pub fn render_sidebar(f: &mut Frame, area: Rect, theme: &Theme, profile_tree: &ProfileTreeResponse) {
    let sidebar_block = Block::default()
        .style(Style::default().bg(theme.bg));

    let mut items = Vec::new();

    for profile in &profile_tree.profiles {
        // Profile header
        items.push(ListItem::new(Line::from(vec![
            Span::styled("📁 ", Style::default().fg(theme.accent)),
            Span::styled(&profile.name, Style::default().fg(theme.highlight)),
        ])));

        // Profile tables
        for (table_idx, table) in profile.tables.iter().enumerate() {
            let is_last_table = table_idx == profile.tables.len() - 1;
            let tree_prefix = if is_last_table { "└─ " } else { "├─ " };

            // Table name
            items.push(ListItem::new(Line::from(vec![
                Span::styled(format!("  {}", tree_prefix), Style::default().fg(theme.fg)),
                Span::styled(&table.name, Style::default().fg(theme.fg)),
            ])));

            // Dependencies
            if !table.depends_on.is_empty() {
                let dep_prefix = if is_last_table { "   " } else { "│  " };
                let deps = table.depends_on.join(", ");

                items.push(ListItem::new(Line::from(vec![
                    Span::styled(format!("  {}   └─ ", dep_prefix), Style::default().fg(theme.secondary)),
                    Span::styled(format!("→ {}", deps), Style::default().fg(theme.secondary)),
                ])));
            }
        }
    }

    let list = List::new(items)
        .block(sidebar_block)
        .highlight_style(Style::default().fg(theme.highlight))
        .highlight_symbol(">>");

    f.render_widget(list, area);
}
