// src/pages/intro/ui.rs
use crate::components::render_button;
use crate::config::colors::themes::Theme;
use crate::focus_manager::FocusQuery;
use crate::focus_manager::FocusTarget;
use crate::pages::intro::IntroButton;
use crate::pages::intro::IntroState;
use crate::state::app::state::AppState;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

const INTRO_CONTENT_WIDTH: u16 = 96;

pub fn render_intro(
    f: &mut Frame,
    intro_state: &IntroState,
    area: Rect,
    theme: &Theme,
    app_state: &AppState,
    focus_query: &FocusQuery,
) {
    f.render_widget(Block::default().style(theme.text.patch(theme.app_bg)), area);

    let content_width = area.width.min(INTRO_CONTENT_WIDTH);
    let content_area = Rect::new(
        area.x + area.width.saturating_sub(content_width) / 2,
        area.y.saturating_add(1),
        content_width,
        area.height.saturating_sub(1),
    );
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Min(0),
        ])
        .split(content_area);

    let title = Line::from(vec![
        Span::styled("Kompress", theme.active_item),
        Span::styled(" v", theme.text),
        Span::styled(env!("CARGO_PKG_VERSION"), theme.text),
    ]);
    let header = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[0]);
    f.render_widget(Paragraph::new(title), header[0]);
    f.render_widget(
        Paragraph::new(crate::tr!(
            "intro-theme",
            "name" => app_state.theme_manager.current().name().to_string()
        ))
        .style(theme.muted),
        rows[1],
    );

    if let Some(username) = app_state.auth_state.decoded_username.as_deref() {
        let role = app_state
            .auth_state
            .role
            .as_ref()
            .map(|role| role.as_str())
            .unwrap_or_default();
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(username, theme.text),
                Span::styled(format!(" · {role}"), theme.text),
            ]))
            .alignment(Alignment::Right),
            header[1],
        );
    }

    f.render_widget(
        Paragraph::new(crate::tr!("intro-forms-title")).style(theme.active_item),
        rows[2],
    );

    let workspace = app_state
        .selected_profile
        .as_deref()
        .filter(|profile| !profile.is_empty())
        .or_else(|| {
            (!app_state.profile_tree.shared_profile_name.is_empty())
                .then_some(app_state.profile_tree.shared_profile_name.as_str())
        })
        .map(str::to_string)
        .unwrap_or_else(|| crate::tr!("common-unknown"));
    f.render_widget(
        Paragraph::new(crate::tr!(
            "intro-workspace",
            "profile" => workspace
        ))
        .style(theme.text),
        rows[3],
    );

    let open_forms_focused =
        focus_query.is_focused(&FocusTarget::Button((IntroButton::Continue).into()));
    let open_forms = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(1), Constraint::Length(12)])
        .split(rows[4]);
    render_button(
        f,
        open_forms[0],
        &crate::tr!("intro-btn-continue"),
        open_forms_focused,
        theme,
    );
    let input_style = if open_forms_focused {
        theme.text.patch(theme.styles.text_focus)
    } else {
        theme.text
    };
    f.render_widget(
        Paragraph::new(intro_state.table_number_input.as_str())
            .style(input_style)
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .title(" # ")
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(if open_forms_focused {
                        theme.border_active.fg.unwrap_or_default()
                    } else {
                        theme.border.fg.unwrap_or_default()
                    })),
            ),
        open_forms[1],
    );
    if open_forms_focused {
        f.render_widget(
            Paragraph::new(crate::tr!("intro-table-number-hint"))
                .style(theme.text)
                .alignment(Alignment::Center),
            rows[5],
        );
    }

    let buttons = [
        (crate::tr!("intro-btn-admin"), IntroButton::Admin),
        (crate::tr!("intro-btn-auth"), IntroButton::Auth),
        (
            crate::tr!("intro-btn-document-archive"),
            IntroButton::DocumentArchive,
        ),
        (crate::tr!("intro-btn-posting-templates"), IntroButton::PostingTemplates),
        (crate::tr!("intro-btn-keybindings"), IntroButton::Keybindings),
    ];

    let button_areas = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(vec![
            Constraint::Ratio(1, buttons.len() as u32);
            buttons.len()
        ])
        .split(rows[6]);
    for (area, (text, index)) in button_areas.iter().zip(&buttons) {
        let active = focus_query.is_focused(&FocusTarget::Button((*index).into()));
        render_button(f, *area, text, active, theme);
    }
}
