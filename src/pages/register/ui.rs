// src/pages/register/ui.rs

use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::register::RegisterButton;
use crate::pages::register::RegisterFormState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use crate::{config::colors::themes::Theme, state::app::state::AppState};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::{Color, Style},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use tui_pages::canvas::render_canvas;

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
        .border_style(theme.border)
        .title(" Register ")
        .style(theme.app_bg);

    f.render_widget(block, area);

    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(7), // Form (5 fields + padding)
            Constraint::Length(1), // Help text line
            Constraint::Length(1), // Error message
            Constraint::Length(3), // Buttons
        ])
        .split(inner_area);

    // Render the form canvas
    let input_rect = render_canvas(f, chunks[0], editor, &theme.canvas);

    // --- HELP TEXT ---
    let help_text = Paragraph::new("* are optional fields")
        .style(theme.text)
        .alignment(Alignment::Center);
    f.render_widget(help_text, chunks[1]);

    // --- ERROR MESSAGE ---
    if let Some(err) = &state.error_message {
        f.render_widget(
            Paragraph::new(err.as_str())
                .style(Style::default().fg(Color::Red))
                .alignment(Alignment::Center),
            chunks[2],
        );
    }

    // --- BUTTONS ---
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[3]);

    // Register Button
    let register_active =
        focus_query.is_focused(&FocusTarget::Button(RegisterButton::Register.index()));
    let register_style = if register_active {
        theme.button_active
    } else {
        theme.button
    };
    let register_border = if register_active {
        theme.border_active
    } else {
        theme.border
    };

    f.render_widget(
        Paragraph::new("Register")
            .style(register_style)
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Plain)
                    .border_style(register_border),
            ),
        button_chunks[0],
    );

    // Return Button
    let return_active =
        focus_query.is_focused(&FocusTarget::Button(RegisterButton::Return.index()));
    let return_style = if return_active {
        theme.button_active
    } else {
        theme.button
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
