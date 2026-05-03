use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation::state::{
    AddValidationButton, AddValidationPageState, AddValidationSection,
};
use crate::state::app::state::AppState;
use canvas::TextArea;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
    Frame,
};

pub fn render_add_validation(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationPageState,
    focus_query: &FocusQuery,
) {
    let main_block = Block::default()
        .title(" Add Column Validation ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let preview_selected = matches!(
        focus_query.current,
        Some(FocusTarget::Section(section))
            if section == AddValidationSection::ValidationPreview as usize
    );
    let editor_focused = matches!(
        focus_query.current,
        Some(FocusTarget::InternalCanvasField(_))
    );

    if state.validation_editor_fullscreen && editor_focused {
        let border_style_color = if state.validation_editor.mode() == canvas::AppMode::Edit {
            theme.highlight
        } else {
            theme.secondary
        };

        let block = Block::default()
            .title(Span::styled(
                "Validation JSON  snake_case fields  enum values like CHARS",
                Style::default().fg(theme.fg),
            ))
            .title_alignment(Alignment::Center)
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(border_style_color));
        let widget = TextArea::default().block(block.clone());
        f.render_stateful_widget(widget, inner_area, &mut state.validation_editor);
        f.set_cursor_position(state.validation_editor.cursor(inner_area, Some(&block)));
        return;
    }

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(8),
            Constraint::Length(3),
        ])
        .split(inner_area);

    let top_info_area = main_chunks[0];
    let validation_preview_area = main_chunks[1];
    let buttons_area = main_chunks[2];

    let table_label = if let Some(name) = &state.state.selected_table_name {
        name.clone()
    } else if let Some(id) = state.state.selected_table_id {
        format!("ID {}", id)
    } else {
        "Not Selected".to_string()
    };

    let profile_text = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Profile: {}", state.state.profile_name),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!("Table: {}", table_label),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!("Target Column: {}", state.state.target_column),
            Style::default().fg(theme.fg),
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(profile_text, top_info_area);

    let border_style_color = if preview_selected {
        theme.highlight
    } else {
        theme.secondary
    };
    let title_style = if preview_selected {
        Style::default()
            .fg(theme.highlight)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.fg)
    };

    let block = Block::default()
        .title(Span::styled("Validation Preview", title_style))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_style_color));

    let validation_text = state.validation_editor.text();
    let preview_body = if validation_text.is_empty() {
        Paragraph::new(vec![
            Line::from(Span::styled(
                "Press Enter to open the validation editor.",
                Style::default().fg(theme.secondary),
            )),
            Line::from(Span::styled(
                "Use snake_case field names from FieldValidation JSON.",
                Style::default().fg(theme.secondary),
            )),
            Line::from(Span::styled(
                "Example enum values: CHARS, BYTES, DISPLAY_WIDTH.",
                Style::default().fg(theme.secondary),
            )),
        ])
    } else {
        Paragraph::new(validation_text)
    };
    f.render_widget(
        preview_body.block(block).wrap(Wrap { trim: false }),
        validation_preview_area,
    );

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Min(0),
        ])
        .split(buttons_area);

    let render_button = |f: &mut Frame, area: Rect, label: &str, focused: bool, theme: &Theme| {
        let border_style = if focused {
            Style::default().fg(theme.highlight)
        } else {
            Style::default().fg(theme.secondary)
        };
        let text_style = if focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.secondary)
        };

        f.render_widget(
            Paragraph::new(label)
                .alignment(Alignment::Center)
                .style(text_style)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_type(BorderType::Rounded)
                        .border_style(border_style),
                ),
            area,
        );
    };

    render_button(
        f,
        button_chunks[0],
        "Save",
        matches!(focus_query.current, Some(FocusTarget::Button(idx)) if idx == AddValidationButton::Save.index()),
        theme,
    );
    render_button(
        f,
        button_chunks[1],
        "Cancel",
        matches!(focus_query.current, Some(FocusTarget::Button(idx)) if idx == AddValidationButton::Cancel.index()),
        theme,
    );
}
