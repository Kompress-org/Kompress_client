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
    prelude::Margin,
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

    // Title
    let title = Line::from(vec![
        Span::styled("komp_ac", theme.active_item),
        Span::styled(" v", theme.text),
        Span::styled(env!("CARGO_PKG_VERSION"), theme.muted),
    ]);
    let title_para = Paragraph::new(title).alignment(Alignment::Center);
    f.render_widget(title_para, chunks[1]);

    // Buttons - now with 5 options
    let button_area = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(20),
            Constraint::Percentage(20),
            Constraint::Percentage(20),
            Constraint::Percentage(20),
            Constraint::Percentage(20),
        ])
        .split(chunks[1].inner(Margin {
            horizontal: 1,
            vertical: 1,
        }));

    let buttons = [
        (
            crate::tr!("intro-btn-continue"),
            IntroButton::Continue.index(),
        ),
        (crate::tr!("intro-btn-admin"), IntroButton::Admin.index()),
        (crate::tr!("intro-btn-login"), IntroButton::Login.index()),
        (
            crate::tr!("intro-btn-register"),
            IntroButton::Register.index(),
        ),
        (
            crate::tr!("intro-btn-document-archive"),
            IntroButton::DocumentArchive.index(),
        ),
    ];

    for (i, (text, index)) in buttons.iter().enumerate() {
        let active = focus_query.is_focused(&FocusTarget::Button(*index));
        render_button(f, button_area[i], text, active, theme);
    }
}
