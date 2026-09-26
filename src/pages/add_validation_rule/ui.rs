use crate::components::render_button;
use crate::components::{
    Pane, PaneGroup, PaneLayoutContext, PaneSpec, rule_preview::render_rule_preview_panel,
};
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
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph},
};
use tui_pages::canvas::{render_canvas, render_canvas_without_cursor};

pub fn render_add_validation_rule(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationRulePageState,
    pane_layout: &mut PaneLayoutContext<'_>,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    state.sync_from_focus_query(focus_query);

    let draft = state.editor.data_provider();
    let title = if draft.set_local {
        format!(" {} ", crate::tr!("validation-rule-title-private"))
    } else {
        format!(" {} ", crate::tr!("validation-rule-title-global"))
    };
    let main_block = Block::default()
        .title(title)
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg)
        .style(theme.app_bg);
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

    let wide = main_chunks[1].width >= 110;
    pane_layout.activate(
        "main",
        if wide {
            "wide.editor"
        } else {
            "compact.editor"
        },
    );
    let middle_chunks = if wide {
        PaneGroup::horizontal([
            PaneSpec::new("wide.editor", 58).min_size(36),
            PaneSpec::new("wide.preview", 42).min_size(32),
        ])
        .split(main_chunks[1], pane_layout, "main")
    } else {
        PaneGroup::vertical([
            PaneSpec::new("compact.editor", 14).min_size(10),
            PaneSpec::new("compact.preview", 18).min_size(10),
        ])
        .split(main_chunks[1], pane_layout, "main")
    };

    let suggestions_anchor = if state.rule_type_confirmed {
        render_rule_editor(f, middle_chunks[0], theme, state, focus_query)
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
            crate::tr!(
                "validation-rule-header-profile",
                "profile" => if draft.profile_name.trim().is_empty() {
                    crate::tr!("validation-rule-global")
                } else {
                    draft.profile_name.clone()
                }
            ),
            theme.text,
        )),
        Line::from(Span::styled(
            crate::tr!(
                "validation-rule-header-target",
                "target" => if draft.set_local {
                    crate::tr!("validation-rule-target-private")
                } else {
                    crate::tr!("validation-rule-target-global")
                }
            ),
            theme.text,
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(theme.app_bg),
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
    let _menu_has_focus = focus_query.is_focused(&FocusTarget::Section(ADD_RULE_GUIDE_SECTION))
        || matches!(
            focus_query.current,
            Some(FocusTarget::SectionItem {
                section: ADD_RULE_GUIDE_SECTION,
                ..
            })
        );
    let block = Pane::new(crate::tr!("validation-rule-type-title"))
        .focused(
            focus_query.is_focused(&FocusTarget::Section(ADD_RULE_GUIDE_SECTION))
                || matches!(
                    focus_query.current,
                    Some(FocusTarget::SectionItem { section, .. })
                        if section == ADD_RULE_GUIDE_SECTION
                ),
        )
        .block(theme);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let cursor_item = section_item_focus(focus_query, ADD_RULE_GUIDE_SECTION);
    let items = rule_templates()
        .iter()
        .enumerate()
        .map(|(index, rule)| {
            let style = if cursor_item == Some(index) {
                theme.selection
            } else {
                theme.text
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
    theme: &Theme,
    state: &mut AddValidationRulePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let editor_focused = matches!(focus_query.current, Some(FocusTarget::CanvasField(_)));
    let active_field_rect = if editor_focused {
        render_canvas(f, area, &state.editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, area, &state.editor, &theme.styles)
    };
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
            &AddValidationRulePageState::button_label(*button),
            focus_query.is_focused(&FocusTarget::Button(crate::focus_manager::Control::Button((button).into()))),
            theme,
        );
    }
}
