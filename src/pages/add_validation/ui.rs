use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation::data::AddValidationState;
use crate::pages::add_validation::logic::format_stored_validation_text;
use crate::pages::add_validation::state::{
    AddValidationButton, AddValidationPageState, ADD_VALIDATION_COLUMNS_SECTION,
};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use canvas::render_canvas;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
    Frame,
};

pub fn render_add_validation(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let main_block = Block::default()
        .title(" Add Column Validation ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(14),
            Constraint::Length(3),
        ])
        .split(inner_area);

    let top_info_area = main_chunks[0];
    let middle_area = main_chunks[1];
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

    let middle_chunks = if middle_area.width >= 120 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(24), Constraint::Percentage(76)])
            .split(middle_area)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(12), Constraint::Min(10)])
            .split(middle_area)
    };

    let columns_area = middle_chunks[0];
    let right_area = middle_chunks[1];

    let column_section_item = match &focus_query.current {
        Some(FocusTarget::SectionItem { section, item })
            if *section == ADD_VALIDATION_COLUMNS_SECTION =>
        {
            Some(*item)
        }
        _ => None,
    };
    let displayed_column_index = column_section_item.or_else(|| state.column_list_state.selected());
    let displayed_column = displayed_column_index
        .and_then(|index| state.state.table_columns.get(index))
        .map(String::as_str);
    let displayed_validation = displayed_column.and_then(|column| {
        state
            .state
            .table_validations
            .iter()
            .find(|validation| validation.data_key == column)
    });

    let columns_pane_has_focus = focus_query
        .is_focused(&FocusTarget::Section(ADD_VALIDATION_COLUMNS_SECTION))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem {
                section: ADD_VALIDATION_COLUMNS_SECTION,
                ..
            })
        );
    let columns_block = Block::default()
        .title(" Columns ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(if columns_pane_has_focus {
            Style::default().fg(theme.highlight)
        } else {
            Style::default().fg(theme.secondary)
        });
    let columns_inner = columns_block.inner(columns_area);
    f.render_widget(columns_block, columns_area);

    let column_items = if state.state.table_columns.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No columns loaded.",
            Style::default().fg(theme.secondary),
        )))]
    } else {
        state
            .state
            .table_columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let is_target = state.state.target_column == *column;
                let is_highlighted = displayed_column_index == Some(index);
                let has_validation = state
                    .state
                    .table_validations
                    .iter()
                    .any(|validation| validation.data_key == *column);

                let marker = if is_target {
                    "[*] "
                } else if has_validation {
                    "[v] "
                } else {
                    "[ ] "
                };
                let style = if is_highlighted {
                    Style::default()
                        .fg(theme.bg)
                        .bg(theme.highlight)
                        .add_modifier(Modifier::REVERSED)
                } else if is_target {
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD)
                } else if has_validation {
                    Style::default().fg(theme.fg)
                } else {
                    Style::default().fg(theme.secondary)
                };

                ListItem::new(Line::from(vec![
                    Span::styled(marker, style),
                    Span::styled(column.clone(), style),
                ]))
            })
            .collect()
    };
    let columns_list = List::new(column_items)
        .highlight_style(Style::default())
        .highlight_symbol("");
    f.render_stateful_widget(columns_list, columns_inner, &mut state.column_list_state);

    let right_chunks = if right_area.width >= 100 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(54), Constraint::Percentage(46)])
            .split(right_area)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(22), Constraint::Min(8)])
            .split(right_area)
    };

    let canvas_area = right_chunks[0];
    let preview_area = right_chunks[1];

    let min_editor_height = AddValidationState::INPUT_FIELD_COUNT as u16 + 2;
    let suggestions_anchor = if canvas_area.height >= min_editor_height {
        let active_field_rect = render_canvas(f, canvas_area, &state.editor, theme);
        if state.editor.mode() == canvas::AppMode::Edit {
            active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
                frame_area: f.area(),
                input_rect,
                target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
            })
        } else {
            None
        }
    } else {
        let editor_block = Block::default()
            .title(" Validation Editor ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme.secondary));
        f.render_widget(
            Paragraph::new("Increase terminal height to edit validation fields.")
                .alignment(Alignment::Center)
                .block(editor_block)
                .wrap(Wrap { trim: true }),
            canvas_area,
        );
        None
    };

    let preview_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(preview_area);

    let stored_block = Block::default()
        .title(Span::styled(
            "Current Validations",
            Style::default()
                .fg(theme.secondary)
                .add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.secondary));
    f.render_widget(
        Paragraph::new(format_stored_validation_text(
            displayed_column,
            displayed_validation,
        ))
        .block(stored_block)
        .wrap(Wrap { trim: false }),
        preview_chunks[0],
    );

    let preview_block = Block::default()
        .title(Span::styled(
            "Draft Preview",
            if matches!(focus_query.current, Some(FocusTarget::Button(_))) {
                Style::default().fg(theme.fg)
            } else {
                Style::default()
                    .fg(theme.secondary)
                    .add_modifier(Modifier::BOLD)
            },
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.secondary));
    f.render_widget(
        Paragraph::new(state.preview_text())
            .block(preview_block)
            .wrap(Wrap { trim: false }),
        preview_chunks[1],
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
        focus_query.is_focused(&FocusTarget::Button(AddValidationButton::Save.index())),
        theme,
    );
    render_button(
        f,
        button_chunks[1],
        "Cancel",
        focus_query.is_focused(&FocusTarget::Button(AddValidationButton::Cancel.index())),
        theme,
    );

    suggestions_anchor
}
