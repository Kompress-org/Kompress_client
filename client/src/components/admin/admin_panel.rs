// src/components/admin/admin_panel.rs

use ratatui::{
    widgets::{Block, BorderType, Borders, List, ListItem, ListState, Paragraph},
    style::Style,
    text::{Line, Span, Text},
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    Frame,
};
use common::proto::multieko2::table_definition::ProfileTreeResponse;
use crate::config::colors::themes::Theme;

pub struct AdminPanelState {
    pub list_state: ListState,
    pub profiles: Vec<String>,
}

impl AdminPanelState {
    pub fn new(profiles: Vec<String>) -> Self {
        let mut list_state = ListState::default();
        if !profiles.is_empty() {
            list_state.select(Some(0));
        }
        Self { list_state, profiles }
    }

    pub fn next(&mut self) {
        let i = self.list_state.selected().map_or(0, |i| 
            if i >= self.profiles.len() - 1 { 0 } else { i + 1 });
        self.list_state.select(Some(i));
    }

    pub fn previous(&mut self) {
        let i = self.list_state.selected().map_or(0, |i| 
            if i == 0 { self.profiles.len() - 1 } else { i - 1 });
        self.list_state.select(Some(i));
    }

    pub fn render(
        &mut self,
        f: &mut Frame,
        area: Rect,
        theme: &Theme,
        profile_tree: &ProfileTreeResponse,
        selected_profile: &Option<String>,
    ) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme.accent))
            .style(Style::default().bg(theme.bg));

        let inner_area = block.inner(area);
        f.render_widget(block, area);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(1)])
            .split(inner_area);

        // Title
        let title = Line::from(Span::styled("Admin Panel", Style::default().fg(theme.highlight)));
        let title_widget = Paragraph::new(title).alignment(Alignment::Center);
        f.render_widget(title_widget, chunks[0]);

        // Content
        let content_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(chunks[1]);

        // Profile list
        let items: Vec<ListItem> = self.profiles.iter()
            .map(|p| ListItem::new(Line::from(vec![
                Span::styled(
                    if Some(p) == selected_profile.as_ref() { "✓ " } else { "  " },
                    Style::default().fg(theme.accent)
                ),
                Span::styled(p, Style::default().fg(theme.fg)),
            ])))
            .collect();

        let list = List::new(items)
            .block(Block::default().title("Profiles"))
            .highlight_style(Style::default().bg(theme.highlight).fg(theme.bg));
        
        f.render_stateful_widget(list, content_chunks[0], &mut self.list_state);

        // Profile details
        if let Some(profile) = self.list_state.selected()
            .and_then(|i| profile_tree.profiles.get(i)) 
        {
            let mut text = Text::default();
            text.lines.push(Line::from(vec![
                Span::styled("Profile: ", Style::default().fg(theme.accent)),
                Span::styled(&profile.name, Style::default().fg(theme.highlight)),
            ]));

            text.lines.push(Line::from(""));
            text.lines.push(Line::from(Span::styled("Tables:", Style::default().fg(theme.accent))));
            
            for table in &profile.tables {
                let mut line = vec![Span::styled(format!("├─ {}", table.name), theme.fg)];
                if !table.depends_on.is_empty() {
                    line.push(Span::styled(
                        format!(" → {}", table.depends_on.join(", ")),
                        Style::default().fg(theme.secondary)
                    ));
                }
                text.lines.push(Line::from(line));
            }

            let details_widget = Paragraph::new(text)
                .block(Block::default().title("Details"));
            f.render_widget(details_widget, content_chunks[1]);
        }
    }
}
