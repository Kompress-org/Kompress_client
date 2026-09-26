// src/pages/register/ui.rs

use crate::components::render_button;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::register::RegisterButton;
use crate::pages::register::RegisterFormState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use crate::{config::colors::themes::Theme, state::app::state::AppState};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use tui_pages::canvas::{render_canvas, render_canvas_without_cursor};

pub fn render_register(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    register_page: &RegisterFormState,
    _app_state: &AppState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let state = &register_page.state;
    let editor = &register_page.editor;

    // Outer block
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(theme.app_bg)
        .title(format!(" {} ", crate::tr!("register-title")))
        .style(theme.app_bg);

    f.render_widget(block, area);

    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8), // Form (6 fields + padding)
            Constraint::Length(1), // Help text line
            Constraint::Length(1), // Error message
            Constraint::Length(3), // Buttons
        ])
        .split(inner_area);

    // Render the form canvas
    let input_rect = if focus_query.is_on_canvas() {
        render_canvas(f, chunks[0], editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, chunks[0], editor, &theme.styles)
    };

    // --- HELP TEXT ---
    let help_text = Paragraph::new(crate::tr!("register-optional-fields-hint"))
        .style(theme.text)
        .alignment(Alignment::Center);
    f.render_widget(help_text, chunks[1]);

    // --- ERROR MESSAGE ---
    if let Some(err) = &state.error_message {
        f.render_widget(
            Paragraph::new(err.as_str())
                .style(theme.error)
                .alignment(Alignment::Center),
            chunks[2],
        );
    }

    // --- BUTTONS ---
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[3]);

    let register_active =
        focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((RegisterButton::Register).into())));
    render_button(
        f,
        button_chunks[0],
        &crate::tr!("register-button-register"),
        register_active,
        theme,
    );

    let return_active =
        focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((RegisterButton::Return).into())));
    render_button(
        f,
        button_chunks[1],
        &crate::tr!("register-button-return"),
        return_active,
        theme,
    );

    // Render suggestions dropdown if active (library GUI)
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
