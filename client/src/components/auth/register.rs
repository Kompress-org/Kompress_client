// src/components/auth/register.rs

use crate::{
    config::colors::themes::Theme,
    state::pages::auth::RegisterState,
    components::common::dialog,
    state::app::state::AppState,
    modes::handlers::mode_manager::AppMode,
    components::handlers::canvas_bridge::render_canvas_form, // Use our bridge function
};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect, Margin},
    style::{Style, Modifier, Color},
    widgets::{Block, BorderType, Borders, Paragraph, List, ListItem, ListState},
    Frame,
};
use crate::state::app::highlight::HighlightState;

pub fn render_register(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &RegisterState,
    app_state: &AppState,
    is_edit_mode: bool,
    highlight_state: &HighlightState,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(Style::default().fg(theme.border))
        .title(" Register ")
        .style(Style::default().bg(theme.bg));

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

    // --- FORM RENDERING (Using bridge function) ---
    let input_rect = render_canvas_form(
        f,
        chunks[0],
        state,              // RegisterState implements CanvasState
        theme,
        is_edit_mode,
        highlight_state,
    );

    // --- HELP TEXT ---
    let help_text = Paragraph::new("* are optional fields")
        .style(Style::default().fg(theme.fg))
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
    let register_button_index = 0;
    let register_active = if app_state.ui.focus_outside_canvas {
        app_state.focused_button_index== register_button_index
    } else {
        false
    };
    let mut register_style = Style::default().fg(theme.fg);
    let mut register_border = Style::default().fg(theme.border);
    if register_active {
        register_style = register_style.fg(theme.highlight).add_modifier(Modifier::BOLD);
        register_border = register_border.fg(theme.accent);
    }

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
    let return_button_index = 1;
    let return_active = if app_state.ui.focus_outside_canvas {
        app_state.focused_button_index== return_button_index
    } else {
        false
    };
    let mut return_style = Style::default().fg(theme.fg);
    let mut return_border = Style::default().fg(theme.border);
    if return_active {
        return_style = return_style.fg(theme.highlight).add_modifier(Modifier::BOLD);
        return_border = return_border.fg(theme.accent);
    }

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

    // --- AUTOCOMPLETE DROPDOWN (Simple bridge implementation) ---
    if app_state.current_mode == AppMode::Edit {
        if let Some(autocomplete_state) = state.autocomplete_state() {
            if autocomplete_state.is_active && !autocomplete_state.suggestions.is_empty() {
                if let Some(field_rect) = input_rect {
                    render_simple_autocomplete_dropdown(f, field_rect, f.area(), theme, autocomplete_state);
                }
            }
        }
    }

    // --- DIALOG ---
    if app_state.ui.dialog.dialog_show {
        dialog::render_dialog(
            f,
            f.area(),
            theme,
            &app_state.ui.dialog.dialog_title,
            &app_state.ui.dialog.dialog_message,
            &app_state.ui.dialog.dialog_buttons,
            app_state.ui.dialog.dialog_active_button_index,
            app_state.ui.dialog.is_loading,
        );
    }
}

/// Simple autocomplete dropdown renderer (bridge implementation)
fn render_simple_autocomplete_dropdown(
    f: &mut Frame,
    input_rect: Rect,
    frame_area: Rect,
    theme: &Theme,
    autocomplete_state: &canvas::AutocompleteState<String>,
) {
    if autocomplete_state.is_loading {
        // Show loading indicator
        let loading_area = Rect {
            x: input_rect.x,
            y: input_rect.y + 1,
            width: input_rect.width,
            height: 3,
        };
        
        let loading_paragraph = Paragraph::new("Loading suggestions...")
            .style(Style::default().fg(theme.fg))
            .block(
                Block::default()
                    .borders(ratatui::widgets::Borders::ALL)
                    .border_style(Style::default().fg(theme.accent))
                    .style(Style::default().bg(theme.bg)),
            );
        
        f.render_widget(loading_paragraph, loading_area);
        return;
    }

    if autocomplete_state.suggestions.is_empty() {
        return;
    }

    // Calculate dropdown position
    let dropdown_height = (autocomplete_state.suggestions.len() as u16).min(8) + 2;
    let dropdown_width = input_rect.width.max(20);
    
    let mut dropdown_area = Rect {
        x: input_rect.x,
        y: input_rect.y + 1,
        width: dropdown_width,
        height: dropdown_height,
    };

    // Keep dropdown within bounds
    if dropdown_area.bottom() > frame_area.height {
        dropdown_area.y = input_rect.y.saturating_sub(dropdown_height);
    }
    if dropdown_area.right() > frame_area.width {
        dropdown_area.x = frame_area.width.saturating_sub(dropdown_width);
    }

    // Create list items
    let items: Vec<ListItem> = autocomplete_state
        .suggestions
        .iter()
        .enumerate()
        .map(|(i, suggestion)| {
            let is_selected = autocomplete_state.selected_index == Some(i);
            let style = if is_selected {
                Style::default()
                    .fg(theme.bg)
                    .bg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg).bg(theme.bg)
            };
            
            ListItem::new(suggestion.display_text.as_str()).style(style)
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(ratatui::widgets::Borders::ALL)
            .border_style(Style::default().fg(theme.accent))
            .style(Style::default().bg(theme.bg)),
    );

    let mut list_state = ListState::default();
    list_state.select(autocomplete_state.selected_index);

    f.render_stateful_widget(list, dropdown_area, &mut list_state);
}
