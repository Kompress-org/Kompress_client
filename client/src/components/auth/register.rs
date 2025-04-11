// src/components/auth/register.rs

use crate::{
    config::colors::themes::Theme,
    state::pages::auth::RegisterState, // Use RegisterState
    components::common::{dialog, autocomplete},    
    state::state::AppState,
    state::canvas_state::CanvasState,
};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect, Margin},
    style::{Style, Modifier, Color},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
    Frame,
};

pub fn render_register(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &RegisterState, // Use RegisterState
    app_state: &AppState,
    is_edit_mode: bool,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(Style::default().fg(theme.border))
        .title(" Register ") // Update title
        .style(Style::default().bg(theme.bg));

    f.render_widget(block, area);

    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    // Adjust constraints for 4 fields + error + buttons
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(7), // Form (5 fields + padding)
            Constraint::Length(1), // Error message
            Constraint::Length(3), // Buttons
        ])
        .split(inner_area);

    // --- FORM RENDERING (Manual) ---
    let form_area = chunks[0];
    let field_labels = [
        "Username",
        "Email (Optional)",
        "Password (Optional)",
        "Confirm Password",
        "Role (Optional)",
    ];
    let num_fields = field_labels.len();

    // Layout for labels and inputs within the form area
    let form_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(form_area);

    let label_area = form_layout[0];
    let input_area = form_layout[1];

    // Calculate vertical layout for input rows
    let input_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(1); num_fields])
        .split(input_area);

    let mut role_input_rect = Rect::default(); // Store role input rect for dropdown positioning

    // Render labels and inputs row by row
    for i in 0..num_fields {
        let is_active_field = state.current_field() == i;

        // Render Label
        let label = Paragraph::new(format!("{}:", field_labels[i]))
            .style(Style::default().fg(theme.fg))
            .alignment(Alignment::Right);
        let label_rect = Rect {
            x: label_area.x,
            y: input_rows[i].y,
            width: label_area.width.saturating_sub(1),
            height: 1,
        };
        f.render_widget(label, label_rect);

        // Render Input
        let input_value = state.inputs()[i]; // Get value using CanvasState trait
        let input_widget = Paragraph::new(input_value.as_str())
            .style(if is_active_field {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.fg)
            });
        f.render_widget(input_widget, input_rows[i]);

        if i == 4 { // Store the role input field's Rect
            role_input_rect = input_rows[i];
        }

        // Set cursor for the active field
        if is_active_field && is_edit_mode {
            f.set_cursor(input_rows[i].x + state.current_cursor_pos() as u16, input_rows[i].y);
        }
    }

    // --- ERROR MESSAGE ---
    if let Some(err) = &state.error_message {
        f.render_widget(
            Paragraph::new(err.as_str())
                .style(Style::default().fg(Color::Red))
                .alignment(Alignment::Center),
            chunks[1],
        );
    }

    // --- BUTTONS ---
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[2]);

    // Register Button
    let register_button_index = 0;
    let register_active = if app_state.ui.focus_outside_canvas {
        app_state.general.selected_item == register_button_index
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
        Paragraph::new("Register") // Update button text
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

    // Return Button (logic remains similar)
    let return_button_index = 1;
    let return_active = if app_state.ui.focus_outside_canvas {
        app_state.general.selected_item == return_button_index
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

    // --- DIALOG --- (Keep dialog logic)
    if app_state.ui.dialog.dialog_show {
        dialog::render_dialog(
            f,
            f.area(),
            theme,
            &app_state.ui.dialog.dialog_title,
            &app_state.ui.dialog.dialog_message,
            &app_state.ui.dialog.dialog_buttons,
            app_state.ui.dialog.dialog_active_button_index,
        );
    }

    // --- AUTOCOMPLETE DROPDOWN RENDERING ---
    if state.show_role_suggestions && !state.role_suggestions.is_empty() {
        // Calculate dropdown area below the role input field
        let dropdown_height = (state.role_suggestions.len() as u16).min(5) + 2; // Max 5 suggestions + border
        let dropdown_area = Rect {
            x: role_input_rect.x,
            y: role_input_rect.y + 1, // Position below the input line
            width: role_input_rect.width.max(20), // Ensure minimum width
            height: dropdown_height,
        };

        // Ensure dropdown doesn't go off screen (simple vertical check)
        let screen_height = f.size().height;
        let clamped_dropdown_area = if dropdown_area.bottom() > screen_height {
            Rect::new(dropdown_area.x, dropdown_area.y.saturating_sub(dropdown_height + 1), dropdown_area.width, dropdown_area.height)
        } else {
            dropdown_area
        };

        autocomplete::render_autocomplete_dropdown(
            f,
            clamped_dropdown_area,
            theme,
            &state.role_suggestions,
            state.selected_suggestion_index,
        );
    }
}
