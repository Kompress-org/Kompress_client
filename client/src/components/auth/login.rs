// src/components/auth/login.rs
use crate::{
    components::form::form::render_generic_form,
    config::colors::themes::Theme,
    state::pages::auth::AuthState,
};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect, Margin},
    style::{Color, Style},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};

pub fn render_login(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AuthState,
) {
    // Main login block with plain borders (matches main form style)
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain) // Matches main form style
        .border_style(Style::default().fg(theme.border))
        .title(" Login ")
        .style(Style::default().bg(theme.bg));

    f.render_widget(block, area);

    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    // Define field names
    let fields = &["Username/Email", "Password"];

    // Split layout for form and buttons
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(3),  // Form area
            Constraint::Length(1), // Error message area
            Constraint::Length(3), // Buttons area
        ])
        .split(inner_area);

    // Render form with plaintext display
    render_generic_form(
        f,
        chunks[0],
        "Login",
        state,
        fields,
        theme,
        !state.return_selected, // is_edit_mode
    );

    // Render buttons
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[2]);

    // Login button
    let login_style = if !state.return_selected {
        Style::default()
            .fg(theme.highlight)
            .add_modifier(ratatui::style::Modifier::BOLD)
    } else {
        Style::default().fg(theme.fg)
    };
    let login_border_style = if !state.return_selected {
        Style::default().fg(theme.accent)
    } else {
        Style::default().fg(theme.border)
    };

    f.render_widget(
        Paragraph::new("Login")
            .style(login_style)
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Plain)
                    .border_style(login_border_style),
            ),
        button_chunks[0],
    );

    // Return button
    let return_style = if state.return_selected {
        Style::default()
            .fg(theme.highlight)
            .add_modifier(ratatui::style::Modifier::BOLD)
    } else {
        Style::default().fg(theme.fg)
    };
    let return_border_style = if state.return_selected {
        Style::default().fg(theme.accent)
    } else {
        Style::default().fg(theme.border)
    };

    f.render_widget(
        Paragraph::new("Return")
            .style(return_style)
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Plain)
                    .border_style(return_border_style),
            ),
        button_chunks[1],
    );

    // Render error message if present
    if let Some(err) = &state.error_message {
        let err_block = Paragraph::new(err.as_str())
            .style(Style::default().fg(Color::Red))
            .alignment(Alignment::Center);
        f.render_widget(err_block, chunks[1]);
    }
}
