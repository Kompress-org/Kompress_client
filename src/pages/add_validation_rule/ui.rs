use crate::components::rule_preview::render_rule_preview_panel;
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation_rule::state::{
    ADD_RULE_GUIDE_SECTION, AddValidationRulePageState,
};
use crate::pages::add_validation_rule_picker::data::rule_templates;
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph},
};
use tui_pages::canvas::{DefaultCanvasTheme, render_canvas};

pub fn render_add_validation_rule(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationRulePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    state.sync_from_focus_query(focus_query);

    let draft = state.editor.data_provider();
    let title = if draft.set_local {
        " Add Rule - Private To Set "
    } else {
        " Add Rule - Global "
    };
    let main_block = Block::default()
        .title(title)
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
            Constraint::Length(3),
            Constraint::Min(14),
            Constraint::Length(3),
        ])
        .split(inner_area);

    render_header(f, main_chunks[0], theme, draft);

    let middle_chunks = if main_chunks[1].width >= 110 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
            .split(main_chunks[1])
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(14), Constraint::Length(18)])
            .split(main_chunks[1])
    };

    let suggestions_anchor = if state.rule_type_confirmed {
        render_rule_editor(f, middle_chunks[0], state, focus_query)
    } else {
        render_rule_menu(f, middle_chunks[0], theme, state, focus_query);
        None
    };
    render_preview(f, middle_chunks[1], theme, state);
    render_buttons(f, main_chunks[2], theme, state, focus_query);

    suggestions_anchor
}

fn render_header(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    draft: &crate::pages::add_validation_rule::data::AddValidationRuleState,
) {
    let header = Paragraph::new(vec![
        Line::from(Span::styled(
            format!(
                "Profile: {}",
                if draft.profile_name.trim().is_empty() {
                    "global"
                } else {
                    draft.profile_name.as_str()
                }
            ),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!(
                "Target: {}",
                if draft.set_local {
                    "inline/private set rule or global reusable rule"
                } else {
                    "global reusable rule"
                }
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

fn render_rule_menu(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &mut AddValidationRulePageState,
    focus_query: &FocusQuery,
) {
    let menu_has_focus = focus_query.is_focused(&FocusTarget::Section(ADD_RULE_GUIDE_SECTION))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem {
                section: ADD_RULE_GUIDE_SECTION,
                ..
            })
        );
    let block = Block::default()
        .title(" Rule Type ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(if menu_has_focus {
            Style::default().fg(theme.highlight)
        } else {
            Style::default().fg(theme.secondary)
        });
    let inner = block.inner(area);
    f.render_widget(block, area);

    let cursor_item = section_item_focus(focus_query, ADD_RULE_GUIDE_SECTION);
    let items = rule_templates()
        .iter()
        .enumerate()
        .map(|(index, rule)| {
            let style = if cursor_item == Some(index) {
                Style::default().fg(theme.bg).bg(theme.highlight)
            } else {
                Style::default().fg(theme.fg)
            };

            ListItem::new(Line::from(vec![
                Span::styled(rule.name, style),
                Span::styled(format!(" - {}", rule.menu_hint), style),
            ]))
        })
        .collect::<Vec<_>>();

    f.render_stateful_widget(
        List::new(items).highlight_symbol(""),
        inner,
        &mut state.guide.rule_list_state,
    );
}

fn section_item_focus(focus_query: &FocusQuery, section_id: usize) -> Option<usize> {
    match focus_query.current {
        Some(FocusTarget::SectionItem { section, item }) if section == section_id => Some(item),
        _ => None,
    }
}

fn render_preview(f: &mut Frame, area: Rect, theme: &Theme, state: &AddValidationRulePageState) {
    render_rule_preview_panel(
        f,
        area,
        theme,
        state.guide.selected_rule(),
        state.editor.data_provider(),
        !state.rule_type_confirmed,
    );
}

fn render_rule_editor(
    f: &mut Frame,
    area: Rect,
    state: &mut AddValidationRulePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let editor_focused = matches!(focus_query.current, Some(FocusTarget::CanvasField(_)));
    let active_field_rect = render_canvas(f, area, &state.editor, &DefaultCanvasTheme);
    let suggestions_anchor =
        if state.editor.mode() == tui_pages::canvas::AppMode::Ins && editor_focused {
            active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
                frame_area: f.area(),
                input_rect,
                target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
            })
        } else {
            None
        };

    suggestions_anchor
}

fn render_buttons(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    state: &AddValidationRulePageState,
    focus_query: &FocusQuery,
) {
    let buttons = state.visible_buttons();
    let mut constraints = Vec::with_capacity(buttons.len() + 1);
    for button in &buttons {
        let width = AddValidationRulePageState::button_label(*button).len() as u16 + 4;
        constraints.push(Constraint::Length(width.max(12)));
    }
    constraints.push(Constraint::Min(0));

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(area);

    for (index, button) in buttons.iter().enumerate() {
        render_button(
            f,
            button_chunks[index],
            AddValidationRulePageState::button_label(*button),
            focus_query.is_focused(&FocusTarget::Button(button.index())),
            theme,
        );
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
