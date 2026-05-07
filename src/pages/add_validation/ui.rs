use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation::logic::format_stored_validation_text;
use crate::pages::add_validation::state::{
    AddValidationButton, AddValidationPageState, ADD_VALIDATION_COLUMNS_SECTION,
    ADD_VALIDATION_RULES_SECTION, ADD_VALIDATION_SETS_SECTION,
};
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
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

    let middle_chunks = if main_chunks[1].width >= 120 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(24),
                Constraint::Percentage(31),
                Constraint::Percentage(45),
            ])
            .split(main_chunks[1])
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(11),
                Constraint::Length(13),
                Constraint::Min(8),
            ])
            .split(main_chunks[1])
    };

    render_columns(f, middle_chunks[0], theme, state, focus_query);
    render_sources(f, middle_chunks[1], theme, state, focus_query);
    render_preview(f, middle_chunks[2], theme, state, focus_query);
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

    let selected_source = if state.state.use_set_assignment {
        state
            .state
            .selected_set()
            .map(|set| format!("Set: {}", set.name))
            .unwrap_or_else(|| "Set: none".to_string())
    } else {
        state
            .state
            .selected_rule()
            .map(|rule| format!("Rule: {}", rule.name))
            .unwrap_or_else(|| "Rule: none".to_string())
    };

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
                "Column: {}  {}",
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

fn render_columns(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    focus_query: &FocusQuery,
) {
    let has_focus = section_has_focus(focus_query, ADD_VALIDATION_COLUMNS_SECTION);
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
                let marker = if is_target {
                    "[*] "
                } else if has_validation {
                    "[v] "
                } else {
                    "[ ] "
                };
                let style = list_item_style(theme, state.column_list_state.selected() == Some(index));
                ListItem::new(Line::from(vec![
                    Span::styled(marker, style),
                    Span::styled(column.clone(), style),
                ]))
            })
            .collect()
    };

    f.render_stateful_widget(
        List::new(items).highlight_symbol(" > "),
        inner,
        &mut state.column_list_state,
    );
}

fn render_sources(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    focus_query: &FocusQuery,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    render_sets(f, chunks[0], theme, state, focus_query);
    render_rules(f, chunks[1], theme, state, focus_query);
}

fn render_sets(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    focus_query: &FocusQuery,
) {
    let has_focus = section_has_focus(focus_query, ADD_VALIDATION_SETS_SECTION);
    let block = pane_block(" Validation Sets ", theme, has_focus || state.state.use_set_assignment);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items = if state.state.validation_sets.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No sets loaded.",
            Style::default().fg(theme.secondary),
        )))]
    } else {
        state
            .state
            .validation_sets
            .iter()
            .enumerate()
            .map(|(index, set)| {
                let style = list_item_style(theme, state.state.selected_set_index == Some(index));
                ListItem::new(Line::from(vec![
                    Span::styled(if state.state.selected_set_index == Some(index) { "[*] " } else { "[ ] " }, style),
                    Span::styled(set.name.clone(), style),
                ]))
            })
            .collect()
    };

    f.render_stateful_widget(
        List::new(items).highlight_symbol(" > "),
        inner,
        &mut state.set_list_state,
    );
}

fn render_rules(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationPageState,
    focus_query: &FocusQuery,
) {
    let has_focus = section_has_focus(focus_query, ADD_VALIDATION_RULES_SECTION);
    let block = pane_block(" Global Rules ", theme, has_focus || !state.state.use_set_assignment);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items = if state.state.validation_rules.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No global rules loaded.",
            Style::default().fg(theme.secondary),
        )))]
    } else {
        state
            .state
            .validation_rules
            .iter()
            .enumerate()
            .map(|(index, rule)| {
                let style = list_item_style(theme, state.state.selected_rule_index == Some(index));
                ListItem::new(Line::from(vec![
                    Span::styled(if state.state.selected_rule_index == Some(index) { "[*] " } else { "[ ] " }, style),
                    Span::styled(rule.name.clone(), style),
                ]))
            })
            .collect()
    };

    f.render_stateful_widget(
        List::new(items).highlight_symbol(" > "),
        inner,
        &mut state.rule_list_state,
    );
}

fn render_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationPageState,
    focus_query: &FocusQuery,
) {
    let displayed_validation = state
        .state
        .table_validations
        .iter()
        .find(|validation| validation.data_key == state.state.target_column);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(area);

    let stored_block = Block::default()
        .title(" Current Column Validation ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.secondary));
    f.render_widget(
        Paragraph::new(format_stored_validation_text(
            Some(&state.state.target_column),
            displayed_validation,
        ))
        .block(stored_block)
        .wrap(Wrap { trim: false }),
        chunks[0],
    );

    let preview_block = Block::default()
        .title(Span::styled(
            " Selected Source ",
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
        chunks[1],
    );
}

fn render_buttons(f: &mut Frame, area: Rect, theme: &Theme, focus_query: &FocusQuery) {
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Min(0),
        ])
        .split(area);

    render_button(
        f,
        button_chunks[0],
        "Apply",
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
}

fn section_has_focus(focus_query: &FocusQuery, section_id: usize) -> bool {
    focus_query.is_focused(&FocusTarget::Section(section_id))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem { section, .. }) if section == section_id
        )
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
