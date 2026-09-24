use crate::components::render_button;
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::auth::{AuthButton, AuthPageState};
use crate::state::app::state::AppState;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    text::Line,
    widgets::{Block, BorderType, Borders, Paragraph},
};

pub fn render_auth(
    f: &mut Frame,
    _state: &AuthPageState,
    area: Rect,
    theme: &Theme,
    app_state: &AppState,
    focus_query: &FocusQuery,
) {
    let block = Block::default()
        .title(format!(" {} ", crate::tr!("auth-title")))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg)
        .style(theme.app_bg);
    let inner_area = block.inner(area);
    f.render_widget(block, area);

    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(40),
            Constraint::Length(7),
            Constraint::Percentage(40),
        ])
        .split(inner_area);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Length(3),
        ])
        .split(vertical[1]);
    f.render_widget(
        Paragraph::new(Line::from(crate::tr!("auth-title"))).alignment(Alignment::Center),
        rows[0],
    );

    let account_access = [
        (AuthButton::Login.index(), crate::tr!("intro-btn-login")),
        (
            AuthButton::Register.index(),
            crate::tr!("intro-btn-register"),
        ),
    ];
    let mut account_management = vec![
        (
            AuthButton::ChangePassword.index(),
            crate::tr!("password-button-change"),
        ),
        (
            AuthButton::ResetPassword.index(),
            crate::tr!("password-button-reset"),
        ),
    ];
    if app_state.auth_state.auth_token.is_some() {
        account_management.push((AuthButton::Security.index(), "Security".into()));
        account_management.push((AuthButton::SshKeys.index(), "SSH keys".into()));
        account_management.push((AuthButton::Logout.index(), crate::tr!("common-logout")));
    }
    account_management.push((AuthButton::Return.index(), crate::tr!("common-cancel")));

    render_button_row(f, rows[1], &account_access, theme, focus_query);
    render_button_row(f, rows[2], &account_management, theme, focus_query);
}

fn render_button_row(
    f: &mut Frame,
    area: Rect,
    buttons: &[(usize, String)],
    theme: &Theme,
    focus_query: &FocusQuery,
) {
    let areas = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(vec![
            Constraint::Ratio(1, buttons.len() as u32);
            buttons.len()
        ])
        .split(area);
    for (area, (index, label)) in areas.iter().zip(buttons) {
        render_button(
            f,
            *area,
            label,
            focus_query.is_focused(&FocusTarget::Button(*index)),
            theme,
        );
    }
}
