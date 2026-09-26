// src/pages/change_password/ui.rs

use crate::components::render_button;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::change_password::{
    ChangePasswordButton, ChangePasswordFormState, PasswordOperation,
};
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use crate::{config::colors::themes::Theme, state::app::state::AppState};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use tui_pages::canvas::{render_canvas, render_canvas_without_cursor};

pub fn render_change_password(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    page: &ChangePasswordFormState,
    _app_state: &AppState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let state = &page.state;
    let editor = &page.editor;

    let title = match page.operation() {
        PasswordOperation::ChangeOwn => crate::tr!("password-title"),
        PasswordOperation::ResetUser => crate::tr!("password-reset-title"),
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(theme.app_bg)
        .title(format!(" {title} "))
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
            Constraint::Length(1), // Help text line
            Constraint::Length(1), // Error message
            Constraint::Length(3), // Buttons
        ])
        .split(inner_area);

    let input_rect = if focus_query.is_on_canvas() {
        render_canvas(f, chunks[0], editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, chunks[0], editor, &theme.styles)
    };

    let help = match page.operation() {
        PasswordOperation::ChangeOwn => crate::tr!("password-empty-current-hint"),
        PasswordOperation::ResetUser => crate::tr!("password-reset-hint"),
    };
    let help_text = Paragraph::new(help)
        .style(theme.text)
        .alignment(Alignment::Center);
    f.render_widget(help_text, chunks[1]);

    if let Some(err) = &state.error_message {
        f.render_widget(
            Paragraph::new(err.as_str())
                .style(theme.error)
                .alignment(Alignment::Center),
            chunks[2],
        );
    }

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[3]);

    let change_active = focus_query
        .is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((ChangePasswordButton::Submit).into())));
    let submit_label = match page.operation() {
        PasswordOperation::ChangeOwn => crate::tr!("password-button-change"),
        PasswordOperation::ResetUser => crate::tr!("password-button-reset"),
    };
    render_button(
        f,
        button_chunks[0],
        &submit_label,
        change_active,
        theme,
    );

    let return_active = focus_query
        .is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((ChangePasswordButton::Return).into())));
    render_button(
        f,
        button_chunks[1],
        &crate::tr!("password-button-return"),
        return_active,
        theme,
    );

    if editor.mode() == tui_pages::canvas::AppMode::Ins {
        input_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    }
}
