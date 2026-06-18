// src/pages/login/ui.rs

use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::login::{LoginButton, LoginFormState};
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use crate::{config::colors::themes::Theme, state::app::state::AppState};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::Modifier,
    widgets::{Block, BorderType, Borders, Paragraph},
};
use tui_pages::canvas::render_canvas;

pub fn render_login(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    login_page: &LoginFormState,
    _app_state: &AppState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let login_state = &login_page.state;
    let editor = &login_page.editor;

    // Main container
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(theme.border)
        .title(" Login ")
        .style(theme.app_bg);

    f.render_widget(block, area);

    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4), // Form (2 fields + padding)
            Constraint::Length(1), // Error message
            Constraint::Length(3), // Buttons
        ])
        .split(inner_area);

    let input_rect = render_canvas(f, chunks[0], editor, &theme.canvas);

    if let Some(err) = &login_state.error_message {
        f.render_widget(
            Paragraph::new(err.as_str())
                .style(theme.error)
                .alignment(Alignment::Center),
            chunks[1],
        );
    }

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[2]);

    // Login Button - use enum index
    let login_active = focus_query.is_focused(&FocusTarget::Button(LoginButton::Login.index()));
    let login_style = if login_active {
        theme.active_item.add_modifier(Modifier::BOLD)
    } else {
        theme.text
    };
    let login_border = if login_active {
        theme.border_active
    } else {
        theme.border
    };

    f.render_widget(
        Paragraph::new("Login")
            .style(login_style)
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Plain)
                    .border_style(login_border),
            ),
        button_chunks[0],
    );

    // Return Button
    let return_active = focus_query.is_focused(&FocusTarget::Button(LoginButton::Return.index()));
    let return_style = if return_active {
        theme.active_item.add_modifier(Modifier::BOLD)
    } else {
        theme.text
    };
    let return_border = if return_active {
        theme.border_active
    } else {
        theme.border
    };

    f.render_widget(
        Paragraph::new("Return")
            .style(return_style)
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Plain)
                    .border_style(return_border),
            ),
        button_chunks[1],
    );

    if editor.mode() == tui_pages::canvas::AppMode::Ins {
        input_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: chunks[0],
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    }
}
