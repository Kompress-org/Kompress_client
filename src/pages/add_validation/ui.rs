use crate::components::rule_preview::render_rule_preview_panel;
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation::logic::build_rule_preview_data_for_stored_validation;
use crate::pages::add_validation::state::{
    is_add_validation_library_picker, AddValidationButton, AddValidationLibraryEntry,
    AddValidationLibraryEntryKind, AddValidationPageState, ADD_VALIDATION_COLUMNS_SECTION,
    ADD_VALIDATION_LIBRARY_SECTION, ADD_VALIDATION_PREVIEW_SECTION,
};
use crate::picker::PickerData;
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use canvas::{render_suggestions_dropdown, DefaultCanvasTheme, TextInput};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Padding, Paragraph, Wrap},
    Frame,
};

pub fn render_add_validation(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationPageState,
    picker: Option<&mut PickerData>,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    state.sync_from_focus_query(focus_query);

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

    render_header(f, main_chunks[0], theme, state);

    let middle_chunks = if main_chunks[1].width >= 110 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(34), Constraint::Percentage(66)])
            .split(main_chunks[1])
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(12),
                Constraint::Length(18),
                Constraint::Min(18),
            ])
            .split(main_chunks[1])
    };

    if middle_chunks.len() == 2 {
        render_left_sidebar(f, middle_chunks[0], theme, state, picker, focus_query);
        render_preview(f, middle_chunks[1], theme, state, focus_query);
    } else {
        render_columns(f, middle_chunks[0], theme, state, focus_query);
        render_library(f, middle_chunks[1], theme, state, picker, focus_query);
        render_preview(f, middle_chunks[2], theme, state, focus_query);
    }

    render_buttons(f, main_chunks[2], theme, focus_query);
    None
}

fn render_header(f: &mut Frame, area: Rect, theme: &Theme, state: &AddValidationPageState) {
    let table_label = if let Some(name) = &state.state.selected_table_name {
        name.clone()
    } else if let Some(id) = state.state.selected_table_id {
        format!("ID {}", id)
    } else {
        "Not Selected".to_string()
    };

    let selected_source = state
        .selected_column_assignment()
        .and_then(|assignment| assignment.pending_source.as_ref())
        .map(|source| source.label())
        .unwrap_or_else(|| "No pending assignment".to_string());

    let header = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Profile: {}", state.state.profile_name),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!("Table: {}", table_label),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!(
                "Column: {}  Assignment: {}",
                state.state.target_column, selected_source
            ),
            Style::default().fg(theme.fg),
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(header, area);
}

fn render_left_sidebar(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    picker: Option<&mut PickerData>,
    focus_query: &FocusQuery,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(10), Constraint::Min(12)])
        .split(area);

    render_columns(f, chunks[0], theme, state, focus_query);
    render_library(f, chunks[1], theme, state, picker, focus_query);
}

fn render_columns(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    focus_query: &FocusQuery,
) {
    let has_focus = section_has_focus(focus_query, ADD_VALIDATION_COLUMNS_SECTION);
    let cursor_item = section_item_focus(focus_query, ADD_VALIDATION_COLUMNS_SECTION);
    let block = pane_block(" Columns ", theme, has_focus);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items = if state.state.table_columns.is_empty() {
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
                let has_validation = state
                    .state
                    .table_validations
                    .iter()
                    .any(|validation| validation.data_key == *column);
                let assignment = state.column_assignment(column);
                let marker = if is_target {
                    "[*] "
                } else if assignment.is_some_and(|assignment| assignment.dirty) {
                    "[+] "
                } else if has_validation {
                    "[v] "
                } else {
                    "[ ] "
                };
                let style = column_item_style(theme, cursor_item == Some(index));
                let mut spans = vec![
                    Span::styled(marker, style),
                    Span::styled(column.clone(), style),
                ];
                if let Some(source) = assignment.and_then(|assignment| assignment.pending_source.as_ref()) {
                    spans.push(Span::styled(format!("  {}", source.label()), style));
                } else if let Some(label) = state.stored_validation_label_for_column(column) {
                    spans.push(Span::styled(format!("  {}", label), style));
                }
                ListItem::new(Line::from(spans))
            })
            .collect()
    };

    f.render_stateful_widget(
        List::new(items).highlight_symbol(""),
        inner,
        &mut state.column_list_state,
    );
}

fn column_item_style(theme: &Theme, selected: bool) -> Style {
    row_highlight_style(theme, selected)
}

fn row_highlight_style(theme: &Theme, selected: bool) -> Style {
    if selected {
        Style::default().fg(theme.bg).bg(theme.highlight)
    } else {
        Style::default().fg(theme.fg)
    }
}

fn render_library(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    picker: Option<&mut PickerData>,
    focus_query: &FocusQuery,
) {
    let section_focused = section_has_focus(focus_query, ADD_VALIDATION_LIBRARY_SECTION);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(area);

    if let Some(picker) = picker {
        let search_active = is_add_validation_library_picker(picker);
        render_library_search(f, chunks[0], theme, Some(&mut *picker), search_active);
        render_library_items(
            f,
            chunks[1],
            theme,
            state,
            Some(&mut *picker),
            section_focused || search_active,
            None,
        );
        render_picker_suggestions(f, chunks[0], picker);
    } else {
        render_library_search(f, chunks[0], theme, None, false);
        render_library_items(
            f,
            chunks[1],
            theme,
            state,
            None,
            section_focused,
            section_item_focus(focus_query, ADD_VALIDATION_LIBRARY_SECTION),
        );
    }
}

fn render_picker_suggestions(f: &mut Frame, input_area: Rect, picker: &PickerData) {
    render_suggestions_dropdown(
        f,
        f.area(),
        suggestion_anchor(input_area),
        &DefaultCanvasTheme,
        picker.input_ref(),
    );
}

fn suggestion_anchor(area: Rect) -> Rect {
    Rect {
        x: area.x.saturating_add(2),
        y: area.y.saturating_add(1),
        ..area
    }
}

fn render_library_search(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    picker: Option<&mut PickerData>,
    search_active: bool,
) {
    let border_style = if search_active {
        Style::default().fg(theme.highlight)
    } else {
        Style::default().fg(theme.secondary)
    };
    let query_block = Block::default()
        .title(" Search ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .padding(Padding::left(1))
        .border_style(border_style);

    if let Some(picker) = picker {
        let placeholder = picker.query_placeholder.clone();
        picker.input_mut().set_placeholder(placeholder);
        let input_widget = TextInput::default()
            .block(query_block.clone())
            .suggestion_style(Style::default().fg(theme.secondary).bg(theme.bg))
            .style(Style::default().fg(theme.fg).bg(theme.bg));
        f.render_stateful_widget(input_widget, area, picker.input_mut());
        if search_active {
            let (cx, cy) = picker.input_ref().cursor(area, Some(&query_block));
            f.set_cursor_position((cx, cy));
        }
    } else {
        f.render_widget(
            Paragraph::new("Press picker_toggle to search sets and global rules.")
                .style(Style::default().fg(theme.secondary))
                .block(query_block),
            area,
        );
    }
}

fn render_library_items(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    picker: Option<&mut PickerData>,
    focused: bool,
    cursor_item: Option<usize>,
) {
    let block = pane_block(" Library ", theme, focused);
    let inner = block.inner(area);
    f.render_widget(block, area);

    if let Some(picker) = picker {
        state.sync_library_picker(picker);
        let current_selection = state.applied_library_entry();
        let items = if picker.filtered_len() == 0 {
            vec![ListItem::new(Line::from(Span::styled(
                "No sets or global rules match this search.",
                Style::default().fg(theme.secondary),
            )))]
        } else {
            picker
                .visible_entries()
                .map(|(filtered_index, entry)| {
                    let selected = picker.selected_filtered_index == Some(filtered_index);
                    let style = row_highlight_style(theme, selected);
                    let applied = AddValidationLibraryEntry::from_picker_entry(entry)
                        .is_some_and(|library_entry| current_selection == Some(library_entry));
                    let kind_label = entry
                        .fields
                        .iter()
                        .find(|field| field.key == "kind_label")
                        .map(|field| field.value.as_str())
                        .unwrap_or("item")
                        .to_uppercase();
                    let detail = entry
                        .fields
                        .iter()
                        .find(|field| field.key == "details" || field.key == "description")
                        .map(|field| field.value.as_str())
                        .filter(|value| !value.trim().is_empty())
                        .unwrap_or("");

                    let mut spans = vec![
                        Span::styled(if applied { "[*] " } else { "[ ] " }, style),
                        Span::styled(format!("[{}] ", kind_label), style),
                        Span::styled(entry.label.clone(), style),
                    ];
                    if !detail.is_empty() {
                        spans.push(Span::styled(format!("  {}", detail), style));
                    }

                    ListItem::new(Line::from(spans))
                })
                .collect()
        };
        let mut list_state = ratatui::widgets::ListState::default();
        list_state.select(picker.selected_filtered_index);
        f.render_stateful_widget(List::new(items).highlight_symbol(""), inner, &mut list_state);
        return;
    }

    let entries = state.library_entries();
    let items = if entries.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No sets or global rules loaded.",
            Style::default().fg(theme.secondary),
        )))]
    } else {
        entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let focused_row = cursor_item == Some(index);
                let style = row_highlight_style(theme, focused_row);
                let marker = if state.applied_library_entry() == Some(*entry) {
                    "[*] "
                } else {
                    "[ ] "
                };
                match entry.kind {
                    AddValidationLibraryEntryKind::ValidationSet => {
                        let set = &state.state.validation_sets[entry.index];
                        ListItem::new(Line::from(vec![
                            Span::styled(marker, style),
                            Span::styled("[SET] ", style),
                            Span::styled(set.name.clone(), style),
                            Span::styled(format!("  {} rules", set.rule_items.len()), style),
                        ]))
                    }
                    AddValidationLibraryEntryKind::GlobalRule => {
                        let rule = &state.state.validation_rules[entry.index];
                        let description = rule
                            .description
                            .as_deref()
                            .filter(|description| !description.trim().is_empty())
                            .unwrap_or("no description");
                        ListItem::new(Line::from(vec![
                            Span::styled(marker, style),
                            Span::styled("[RULE] ", style),
                            Span::styled(rule.name.clone(), style),
                            Span::styled(format!("  {}", description), style),
                        ]))
                    }
                }
            })
            .collect()
    };

    f.render_stateful_widget(
        List::new(items).highlight_symbol(""),
        inner,
        &mut state.library_list_state,
    );
}

fn render_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationPageState,
    focus_query: &FocusQuery,
) {
    if let Some(validation) = state.selected_column_validation() {
        if let Some(entry) =
            state.stored_validation_library_entry_for_column(&state.state.target_column)
        {
            if let Some(rule_items) = state.rule_items_for_library_entry(entry) {
                render_existing_set_preview(
                    f,
                    area,
                    theme,
                    state,
                    focus_query,
                    rule_items,
                    state.preview_data_for_library_entry(entry),
                );
                return;
            }

            match state.preview_data_for_library_entry(entry) {
                Ok(Some(preview)) => {
                    render_rule_preview_panel(f, area, theme, preview.template, &preview.draft, false);
                }
                Ok(None) => render_preview_message(f, area, theme, " Preview ", "No rules to preview."),
                Err(error) => render_preview_message(
                    f,
                    area,
                    theme,
                    " Preview ",
                    &format!("Preview unavailable: {}", error),
                ),
            }
            return;
        }

        match build_rule_preview_data_for_stored_validation(&state.state.profile_name, validation) {
            Ok(preview) => {
                render_rule_preview_panel(f, area, theme, preview.template, &preview.draft, false);
            }
            Err(error) => render_preview_message(
                f,
                area,
                theme,
                " Preview ",
                &format!("Preview unavailable: {}", error),
            ),
        }
        return;
    }

    if let Some(rule_items) = state.selected_preview_rule_items() {
        render_existing_set_preview(
            f,
            area,
            theme,
            state,
            focus_query,
            rule_items,
            state.existing_selection_preview_data(),
        );
        return;
    }

    if let Ok(Some(preview)) = state.existing_selection_preview_data() {
        render_rule_preview_panel(f, area, theme, preview.template, &preview.draft, false);
        return;
    }

    render_preview_message(
        f,
        area,
        theme,
        " Preview ",
        "Select a set or global rule in Library to preview it.",
    );
}

fn render_existing_set_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationPageState,
    focus_query: &FocusQuery,
    rule_items: &[common::proto::komp_ac::table_validation::ValidationSetRuleItem],
    preview_data: anyhow::Result<
        Option<crate::pages::add_validation::logic::AssignmentRulePreviewData>,
    >,
) {
    let section_focused = section_has_focus(focus_query, ADD_VALIDATION_PREVIEW_SECTION);
    let max_list_height = rule_items.len().min(6) as u16 + 2;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(max_list_height), Constraint::Min(10)])
        .split(area);

    let block = pane_block(" Set Rules ", theme, section_focused);
    let inner = block.inner(chunks[0]);
    f.render_widget(block, chunks[0]);

    let items = rule_items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let selected = section_item_focus(focus_query, ADD_VALIDATION_PREVIEW_SECTION) == Some(index);
            let style = list_item_style(theme, selected);
            let name = item
                .name
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or("(unnamed)");
            ListItem::new(Line::from(Span::styled(name.to_string(), style)))
        })
        .collect::<Vec<_>>();

    let mut list_state = state.preview_rule_list_state.clone();
    if list_state.selected().is_none() && !rule_items.is_empty() {
        list_state.select(Some(0));
    }
    f.render_stateful_widget(
        List::new(items).highlight_symbol(""),
        inner,
        &mut list_state,
    );

    match preview_data {
        Ok(Some(preview)) => {
            render_rule_preview_panel(f, chunks[1], theme, preview.template, &preview.draft, false);
        }
        Ok(None) => render_preview_message(f, chunks[1], theme, " Preview ", "No rules to preview."),
        Err(error) => render_preview_message(
            f,
            chunks[1],
            theme,
            " Preview ",
            &format!("Preview unavailable: {}", error),
        ),
    }
}

fn render_preview_message(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    title: &str,
    message: &str,
) {
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.secondary));
    f.render_widget(
        Paragraph::new(message)
            .style(Style::default().fg(theme.secondary))
            .block(block)
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn render_buttons(f: &mut Frame, area: Rect, theme: &Theme, focus_query: &FocusQuery) {
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Min(0),
        ])
        .split(area);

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
        "Remove",
        focus_query.is_focused(&FocusTarget::Button(AddValidationButton::Remove.index())),
        theme,
    );
    render_button(
        f,
        button_chunks[2],
        "Cancel",
        focus_query.is_focused(&FocusTarget::Button(AddValidationButton::Cancel.index())),
        theme,
    );
}

fn section_has_focus(focus_query: &FocusQuery, section_id: usize) -> bool {
    focus_query.is_focused(&FocusTarget::Section(section_id))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem { section, .. }) if section == section_id
        )
}

fn section_item_focus(focus_query: &FocusQuery, section_id: usize) -> Option<usize> {
    match focus_query.current {
        Some(FocusTarget::SectionItem { section, item }) if section == section_id => Some(item),
        _ => None,
    }
}

fn pane_block<'a>(title: &'a str, theme: &Theme, focused: bool) -> Block<'a> {
    Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(if focused {
            Style::default().fg(theme.highlight)
        } else {
            Style::default().fg(theme.secondary)
        })
}

fn list_item_style(theme: &Theme, selected: bool) -> Style {
    if selected {
        Style::default()
            .fg(theme.bg)
            .bg(theme.highlight)
            .add_modifier(Modifier::REVERSED)
    } else {
        Style::default().fg(theme.fg)
    }
}

fn render_button(f: &mut Frame, area: Rect, label: &str, focused: bool, theme: &Theme) {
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
}
