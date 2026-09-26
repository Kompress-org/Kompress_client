// src/pages/login/ui.rs

use crate::components::{Pane, render_button};
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::login::{LoginButton, LoginFormState};
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use crate::{config::colors::themes::Theme, state::app::state::AppState};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Margin, Rect},
    style::Modifier,
    text::Line,
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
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
    let welcome = login_page.is_welcome();

    // Main container
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(theme.app_bg)
        .title(if welcome { " Welcome ".into() } else { format!(" {} ", crate::tr!("login-title")) })
        .style(theme.app_bg);

    f.render_widget(block, area);

    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    let sections = Layout::vertical([Constraint::Length(4), Constraint::Min(0)]).split(inner_area);
    f.render_widget(Paragraph::new(vec![
        Line::styled("komp_ac", theme.muted),
        Line::styled("Welcome back", theme.text.add_modifier(Modifier::BOLD)),
        Line::styled(if welcome { "Connect to your komp_ac workspace." } else { "Sign in to your komp_ac workspace." }, theme.muted),
    ]), sections[0]);
    let panels = if inner_area.width >= 70 {
        Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)]).split(sections[1])
    } else {
        Layout::vertical([Constraint::Length(8), Constraint::Min(9)]).split(sections[1])
    };
    let server_block = Pane::new("Server").block(theme);
    let server_panel = if welcome { sections[1] } else { panels[0] };
    let server_area = server_block.inner(server_panel);
    f.render_widget(server_block, server_panel);
    let server_rows = Layout::vertical([Constraint::Min(0), Constraint::Length(3)]).split(server_area);
    let connection = &login_page.connection;
    let status = match connection.status {
        crate::connection_management::login::Status::Ready => "Server ready",
        crate::connection_management::login::Status::Choose => "Choose a server to connect to.",
        crate::connection_management::login::Status::Unavailable => "Server unavailable",
        crate::connection_management::login::Status::Initial | crate::connection_management::login::Status::Checking => "",
    };
    let mut server_lines = Vec::new();
    if let Some(server) = &connection.connection {
        server_lines.push(Line::styled(server.name.clone(), theme.text.add_modifier(Modifier::BOLD)));
        server_lines.push(Line::from(server.endpoint.clone()));
    }
    server_lines.push(Line::from(status));
    if !connection.error.is_empty() { server_lines.push(Line::from(connection.error.as_str())); }
    f.render_widget(Paragraph::new(server_lines).wrap(Wrap { trim: true }).style(theme.text), server_rows[0]);
    let server_buttons = Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)]).split(server_rows[1]);
    render_button(f, server_buttons[0], "Retry",
        focus_query.is_focused(&FocusTarget::Button(LoginButton::Retry.index())), theme);
    render_button(f, server_buttons[1], "Change server",
        focus_query.is_focused(&FocusTarget::Button(LoginButton::Connections.index())), theme);
    if welcome { return None; }

    let login_block = Pane::new("Sign in").block(theme);
    let login_area = login_block.inner(panels[1]);
    f.render_widget(login_block, panels[1]);
    let chunks = Layout::vertical([Constraint::Min(6), Constraint::Length(3)]).split(login_area);

    let input_rect = if focus_query.is_on_canvas() {
        render_canvas(f, chunks[0], editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, chunks[0], editor, &theme.styles)
    };

    let button_chunks = Layout::default()
        .direction(ratatui::layout::Direction::Horizontal)
        .constraints([Constraint::Percentage(34), Constraint::Percentage(33), Constraint::Percentage(33)])
        .split(chunks[1]);

    let login_active = focus_query.is_focused(&FocusTarget::Button(LoginButton::Login.index()));
    let return_active = focus_query.is_focused(&FocusTarget::Button(LoginButton::Return.index()));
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
        button_chunks[2],
        &secondary_label,
        return_active,
        theme,
    );

    render_button(f, button_chunks[1], "SSH key",
        focus_query.is_focused(&FocusTarget::Button(LoginButton::SshKey.index())), theme);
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
