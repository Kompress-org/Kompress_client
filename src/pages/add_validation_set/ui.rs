use crate::config::colors::themes::Theme;
use crate::components::render_editor_viewport;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_validation_set::state::{AddValidationSetButton, AddValidationSetPageState};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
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
    let draft = state.editor.data_provider();
    let main_block = Block::default()
        .title(" Add Validation Set ")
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
                "Sets: {}  Global rules: {}  Draft items: {}",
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
    f.render_widget(profile_text, main_chunks[0]);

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
        "Set Item Editor",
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
        middle_chunks[1],
    );

    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(12),
            Constraint::Length(16),
            Constraint::Length(14),
            Constraint::Length(13),
            Constraint::Length(10),
            Constraint::Length(12),
            Constraint::Min(0),
        ])
        .split(main_chunks[2]);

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
        "Save Set",
        focus_query.is_focused(&FocusTarget::Button(AddValidationSetButton::SaveSet.index())),
        theme,
    );
    render_button(
        f,
        button_chunks[1],
        "Add Global",
        focus_query.is_focused(&FocusTarget::Button(
            AddValidationSetButton::AddGlobalRule.index()
        )),
        theme,
    );
    render_button(
        f,
        button_chunks[2],
        "Private Rule",
        focus_query.is_focused(&FocusTarget::Button(
            AddValidationSetButton::PrivateRule.index()
        )),
        theme,
    );
    render_button(
        f,
        button_chunks[3],
        "Global Rule",
        focus_query.is_focused(&FocusTarget::Button(
            AddValidationSetButton::GlobalRule.index()
        )),
        theme,
    );
    render_button(
        f,
        button_chunks[4],
        "Guide",
        focus_query.is_focused(&FocusTarget::Button(AddValidationSetButton::Guide.index())),
        theme,
    );
    render_button(
        f,
        button_chunks[5],
        "Cancel",
        focus_query.is_focused(&FocusTarget::Button(AddValidationSetButton::Cancel.index())),
        theme,
    );

    suggestions_anchor
}
