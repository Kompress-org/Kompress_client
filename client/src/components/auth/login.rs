// src/components/login/login.rs
use ratatui::{
    widgets::{Block, BorderType, Borders, List, ListItem, ListState, Paragraph},
    style::Style,
    text::{Line, Span, Text},
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    Frame,
};
use crate::config::colors::themes::Theme;

pub struct LoginState {
    pub fields: Vec<String>,
    pub values: Vec<String>,
    pub selected_field: usize,
}

impl LoginState {
    pub fn new() -> Self {
        Self {
            fields: vec!["Username".to_string(), "Password".to_string()],
            values: vec![String::new(), String::new()],
            selected_field: 0,
        }
    }

    pub fn next_field(&mut self) {
        self.selected_field = (self.selected_field + 1) % self.fields.len();
    }

    pub fn previous_field(&mut self) {
        self.selected_field = if self.selected_field == 0 {
            self.fields.len() - 1
        } else {
            self.selected_field - 1
        };
    }

    pub fn render(&mut self, f: &mut Frame, area: Rect, theme: &Theme) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme.accent))
            .style(Style::default().bg(theme.bg));

        let inner_area = block.inner(area);
        f.render_widget(block, area);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(5),
                Constraint::Min(1),
            ])
            .split(inner_area);

        // Title
        let title = Line::from(Span::styled("Login", Style::default().fg(theme.highlight)));
        let title_widget = Paragraph::new(title).alignment(Alignment::Center);
        f.render_widget(title_widget, chunks[0]);

        // Login form
        let form_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(3),
            ])
            .split(chunks[1]);

        // Username field
        let username_block = Block::default()
            .title("Username")
            .borders(Borders::ALL)
            .border_style(if self.selected_field == 0 {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.border)
            });
        let username = Paragraph::new(self.values[0].as_str())
            .block(username_block);
        f.render_widget(username, form_chunks[0]);

        // Password field
        let password_block = Block::default()
            .title("Password")
            .borders(Borders::ALL)
            .border_style(if self.selected_field == 1 {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.border)
            });
        let password = Paragraph::new("*".repeat(self.values[1].len()))
            .block(password_block);
        f.render_widget(password, form_chunks[1]);

        // Submit button
        let submit_block = Block::default()
            .borders(Borders::ALL)
            .border_style(if self.selected_field == 2 {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.border)
            });
        let submit = Paragraph::new("Submit")
            .block(submit_block)
            .alignment(Alignment::Center);
        f.render_widget(submit, form_chunks[2]);
    }
}
