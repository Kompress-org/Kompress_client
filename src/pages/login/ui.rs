// src/pages/login/ui.rs

use crate::components::render_button;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::login::{LoginButton, LoginFormState};
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use crate::{config::colors::themes::Theme, state::app::state::AppState};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use tui_pages::canvas::{render_canvas, render_canvas_without_cursor};

pub fn render_login(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    login_page: &LoginFormState,
    app_state: &AppState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let editor = &login_page.editor;

    // Main container
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(theme.app_bg)
        .title(format!(" {} ", crate::tr!("login-title")))
        .style(theme.app_bg);

    f.render_widget(block, area);

    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6), // Form (3 fields + padding)
            Constraint::Length(3), // Buttons
            Constraint::Length(1), // Server connection
        ])
        .split(inner_area);

    let input_rect = if focus_query.is_on_canvas() {
        render_canvas(f, chunks[0], editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, chunks[0], editor, &theme.styles)
    };

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(25), Constraint::Percentage(25), Constraint::Percentage(25), Constraint::Percentage(25)])
        .split(chunks[1]);

    let login_active = focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((LoginButton::Login).into())));
    let return_active = focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((LoginButton::Return).into())));
    let secondary_label = if app_state.auth_state.auth_token.is_some() {
        crate::tr!("login-button-return")
    } else {
        crate::tr!("login-button-register")
    };
    render_button(
        f,
        button_chunks[0],
        &crate::tr!("login-button-login"),
        login_active,
        theme,
    );
    render_button(
        f,
        button_chunks[3],
        &secondary_label,
        return_active,
        theme,
    );

    render_button(f, button_chunks[1], "SSH key",
        focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((LoginButton::SshKey).into()))), theme);
    render_button(f, button_chunks[2], "Connections",
        focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((LoginButton::Connections).into()))), theme);

    f.render_widget(
        Paragraph::new(crate::tr!(
            "login-server-status",
            "endpoint" => app_state.server_endpoint.clone()
        ))
        .style(theme.muted)
        .alignment(Alignment::Center),
        chunks[2],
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
