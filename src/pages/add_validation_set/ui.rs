use crate::components::render_editor_viewport;
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation_set::state::{
    AddValidationSetButton, AddValidationSetPageState, ADD_VALIDATION_SET_GLOBAL_RULES_SECTION,
    ADD_VALIDATION_SET_SETS_SECTION,
};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
    Frame,
};

pub fn render_add_validation_set(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationSetPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    state.sync_from_focus_query(focus_query);

    let main_block = Block::default()
        .title(" Rules ")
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
                Constraint::Length(18),
                Constraint::Min(18),
            ])
            .split(main_chunks[1])
    };

    render_library(f, middle_chunks[0], theme, state, focus_query);
    let suggestions_anchor = render_work_area(f, middle_chunks[1], theme, state, focus_query);
    render_buttons(f, main_chunks[2], theme, focus_query);

    suggestions_anchor
}

fn render_header(f: &mut Frame, area: Rect, theme: &Theme, state: &AddValidationSetPageState) {
    let draft = state.editor.data_provider();
    let selected_set = state
        .set_list_state
        .selected()
        .and_then(|index| draft.validation_sets.get(index))
        .map(|set| set.name.as_str())
        .unwrap_or("new draft");

    let profile_text = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Profile: {}", draft.profile_name),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!("Set: {}", draft.set_name_input.trim()),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!(
                "Selected set: {}  Sets: {}  Global rules: {}  Draft items: {}",
                selected_set,
                draft.validation_set_names.len(),
                draft.reusable_rule_names.len(),
                draft.rule_items.len()
            ),
            Style::default().fg(theme.fg),
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(profile_text, area);
}

fn render_library(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    focus_query: &FocusQuery,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(area);

    render_sets(f, chunks[0], theme, state, focus_query);
    render_global_rules(f, chunks[1], theme, state, focus_query);
}

fn render_sets(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    focus_query: &FocusQuery,
) {
    let has_focus = section_has_focus(focus_query, ADD_VALIDATION_SET_SETS_SECTION);
    let block = pane_block(" Existing Sets ", theme, has_focus);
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
                let style = list_item_style(theme, state.set_list_state.selected() == Some(index));
                ListItem::new(Line::from(vec![
                    Span::styled(set.name.clone(), style),
                    Span::styled(format!("  {} rules", set.rule_items.len()), style),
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

fn render_global_rules(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    focus_query: &FocusQuery,
) {
    let has_focus = section_has_focus(focus_query, ADD_VALIDATION_SET_GLOBAL_RULES_SECTION);
    let block = pane_block(" Global Rules ", theme, has_focus);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let items = if state.state.reusable_rules.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No global rules loaded.",
            Style::default().fg(theme.secondary),
        )))]
    } else {
        state
            .state
            .reusable_rules
            .iter()
            .enumerate()
            .map(|(index, rule)| {
                let style = list_item_style(theme, state.rule_list_state.selected() == Some(index));
                let description = rule
                    .description
                    .as_deref()
                    .filter(|description| !description.trim().is_empty())
                    .unwrap_or("no description");
                ListItem::new(Line::from(vec![
                    Span::styled(rule.name.clone(), style),
                    Span::styled(format!("  {}", description), style),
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

fn render_set_editor(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let editor_focused = matches!(focus_query.current, Some(FocusTarget::CanvasField(_)));
    let active_field_rect = render_editor_viewport(
        f,
        area,
        &state.editor,
        theme,
        "Set Item Editor",
        editor_focused,
    );
    if state.editor.mode() == canvas::AppMode::Edit && editor_focused {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    }
}

fn render_work_area(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationSetPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);

    let suggestions_anchor = render_set_editor(f, chunks[0], theme, state, focus_query);
    render_preview(f, chunks[1], theme, state, focus_query);
    suggestions_anchor
}

fn render_preview(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationSetPageState,
    focus_query: &FocusQuery,
) {
    let preview_block = Block::default()
        .title(Span::styled(
            "Set Preview",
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
        area,
    );
}

fn render_buttons(f: &mut Frame, area: Rect, theme: &Theme, focus_query: &FocusQuery) {
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(11),
            Constraint::Length(12),
            Constraint::Length(16),
            Constraint::Length(14),
            Constraint::Length(13),
            Constraint::Length(12),
            Constraint::Min(0),
        ])
        .split(area);

    render_button(
        f,
        button_chunks[0],
        "New Set",
        focus_query.is_focused(&FocusTarget::Button(AddValidationSetButton::NewSet.index())),
        theme,
    );
    render_button(
        f,
        button_chunks[1],
        "Save Set",
        focus_query.is_focused(&FocusTarget::Button(AddValidationSetButton::SaveSet.index())),
        theme,
    );
    render_button(
        f,
        button_chunks[2],
        "Add Global",
        focus_query.is_focused(&FocusTarget::Button(
            AddValidationSetButton::AddGlobalRule.index(),
        )),
        theme,
    );
    render_button(
        f,
        button_chunks[3],
        "Private Rule",
        focus_query.is_focused(&FocusTarget::Button(
            AddValidationSetButton::PrivateRule.index(),
        )),
        theme,
    );
    render_button(
        f,
        button_chunks[4],
        "Global Rule",
        focus_query.is_focused(&FocusTarget::Button(
            AddValidationSetButton::GlobalRule.index(),
        )),
        theme,
    );
    render_button(
        f,
        button_chunks[5],
        "Cancel",
        focus_query.is_focused(&FocusTarget::Button(AddValidationSetButton::Cancel.index())),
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
