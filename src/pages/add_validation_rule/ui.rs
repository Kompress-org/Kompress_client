use crate::components::render_editor_viewport;
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation_rule::state::{
    AddValidationRuleButton, AddValidationRulePageState,
};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
    Frame,
};

pub fn render_add_validation_rule(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddValidationRulePageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let draft = state.editor.data_provider();
    let title = if draft.set_local {
        " Add Private Rule "
    } else {
        " Add Global Rule "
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
            Constraint::Length(4),
            Constraint::Min(14),
            Constraint::Length(3),
        ])
        .split(inner_area);

    let header = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Profile: {}", draft.profile_name),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!(
                "Scope: {}",
                if draft.set_local {
                    "set only"
                } else {
                    "global reusable"
                }
            ),
            Style::default().fg(theme.fg),
        )),
        Line::from(Span::styled(
            format!("Rule: {}", draft.rule_name_input.trim()),
            Style::default().fg(theme.fg),
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(header, main_chunks[0]);

    let middle_chunks = if main_chunks[1].width >= 100 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(main_chunks[1])
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(24), Constraint::Min(8)])
            .split(main_chunks[1])
    };

    let editor_focused = matches!(focus_query.current, Some(FocusTarget::CanvasField(_)));
    let active_field_rect = render_editor_viewport(
        f,
        middle_chunks[0],
        &state.editor,
        theme,
        "Rule Editor",
        editor_focused,
    );
    let suggestions_anchor = if state.editor.mode() == canvas::AppMode::Edit && editor_focused {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    };

    let preview_block = Block::default()
        .title(Span::styled(
            "Rule Preview",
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
        middle_chunks[1],
    );

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Min(0),
        ])
        .split(main_chunks[2]);

    render_button(
        f,
        button_chunks[0],
        "Save",
        focus_query.is_focused(&FocusTarget::Button(AddValidationRuleButton::Save.index())),
        theme,
    );
    render_button(
        f,
        button_chunks[1],
        "Guide",
        focus_query.is_focused(&FocusTarget::Button(AddValidationRuleButton::Guide.index())),
        theme,
    );
    render_button(
        f,
        button_chunks[2],
        "Cancel",
        focus_query.is_focused(&FocusTarget::Button(AddValidationRuleButton::Cancel.index())),
        theme,
    );

    suggestions_anchor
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
