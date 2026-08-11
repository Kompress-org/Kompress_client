// src/pages/intro/ui.rs
use crate::components::render_button;
use crate::config::colors::themes::Theme;
use crate::focus_manager::FocusQuery;
use crate::focus_manager::FocusTarget;
use crate::pages::intro::IntroButton;
use crate::pages::intro::IntroState;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

pub fn render_intro(
    f: &mut Frame,
    _intro_state: &IntroState,
    area: Rect,
    theme: &Theme,
    focus_query: &FocusQuery,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg)
        .style(theme.app_bg);

    let inner_area = block.inner(area);
    f.render_widget(block, area);

    // Center layout
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(40),
            Constraint::Length(5),
            Constraint::Percentage(40),
        ])
        .split(inner_area);
    let center_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(chunks[1]);

    // Title
    let title = Line::from(vec![
        Span::styled("komp_ac", theme.active_item),
        Span::styled(" v", theme.text),
        Span::styled(env!("CARGO_PKG_VERSION"), theme.muted),
    ]);
    let title_para = Paragraph::new(title).alignment(Alignment::Center);
    f.render_widget(title_para, center_rows[0]);

    let buttons = [
        (
            crate::tr!("intro-btn-continue"),
            IntroButton::Continue.index(),
        ),
        (crate::tr!("intro-btn-admin"), IntroButton::Admin.index()),
        (crate::tr!("intro-btn-auth"), IntroButton::Auth.index()),
        (
            crate::tr!("intro-btn-document-archive"),
            IntroButton::DocumentArchive.index(),
        ),
    ];

    let button_areas = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(vec![
            Constraint::Ratio(1, buttons.len() as u32);
            buttons.len()
        ])
        .split(center_rows[1]);
    for (area, (text, index)) in button_areas.iter().zip(&buttons) {
        let active = focus_query.is_focused(&FocusTarget::Button(*index));
        render_button(f, *area, text, active, theme);
    }
}
