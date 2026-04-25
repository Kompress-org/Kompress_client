use crate::components::common::autocomplete;
use crate::config::binds::config::EditorKeybindingMode;
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::admin_panel::add_logic::data::AddLogicState;
use crate::pages::admin_panel::add_logic::state::{
    AddLogicButton, AddLogicPageState, AddLogicSection,
};
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use canvas::{render_canvas, TextArea};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
    Frame,
};

const SCRIPT_PREVIEW_FIELD_INDEX: usize = AddLogicState::INPUT_FIELD_COUNT;

pub fn render_add_logic(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddLogicPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let main_block = Block::default()
        .title(" Add New Logic Script ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border))
        .style(Style::default().bg(theme.bg));
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let script_preview_selected = matches!(
        focus_query.current,
        Some(FocusTarget::Section(section))
            if section == AddLogicSection::ScriptPreview as usize
    );
    let script_editor_focused = matches!(
        focus_query.current,
        Some(FocusTarget::InternalCanvasField(field)) if field == SCRIPT_PREVIEW_FIELD_INDEX
    );

    if state.script_editor_fullscreen && script_editor_focused {
        let border_style_color = if state.script_editor.mode() == canvas::AppMode::Edit {
            theme.highlight
        } else {
            theme.secondary
        };

        let script_title_hint = match state.state.editor_keybinding_mode {
            EditorKeybindingMode::Vim => match state.script_editor.mode() {
                canvas::AppMode::Edit => {
                    "Script  @column  @table.column  Tab suggestions".to_string()
                }
                _ => "Script  @column  @table.column  Tab suggestions".to_string(),
            },
            EditorKeybindingMode::Emacs | EditorKeybindingMode::Default => {
                "Script  @column  @table.column  Tab suggestions".to_string()
            }
        };

        let block = Block::default()
            .title(Span::styled(
                script_title_hint,
                Style::default().fg(theme.fg),
            ))
            .title_alignment(Alignment::Center)
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(border_style_color));
        let widget = TextArea::default().block(block.clone());
        f.render_stateful_widget(widget, inner_area, &mut state.script_editor);
        f.set_cursor_position(state.script_editor.cursor(inner_area, Some(&block)));

        if state.state.script_editor_autocomplete_active
            && !state.state.script_editor_suggestions.is_empty()
        {
            let suggestion_labels = state
                .state
                .script_editor_suggestions
                .iter()
                .map(|suggestion| suggestion.display_text.clone())
                .collect::<Vec<_>>();
            let cursor_line = state.script_editor.current_field();
            let cursor_col = state.script_editor.display_cursor_position();
            let input_rect = Rect {
                x: (inner_area.x + 1 + cursor_col as u16)
                    .min(inner_area.right().saturating_sub(20)),
                y: (inner_area.y + 1 + cursor_line as u16)
                    .min(inner_area.bottom().saturating_sub(5)),
                width: 1,
                height: 1,
            };

            autocomplete::render_autocomplete_dropdown(
                f,
                input_rect,
                f.area(),
                theme,
                &suggestion_labels,
                state.state.script_editor_selected_suggestion_index,
            );
        }

        return None;
    }

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(9),
            Constraint::Min(5),
            Constraint::Length(3),
        ])
        .split(inner_area);

    let top_info_area = main_chunks[0];
    let canvas_area = main_chunks[1];
    let script_content_area = main_chunks[2];
    let buttons_area = main_chunks[3];

    let table_label = if let Some(name) = &state.state.selected_table_name {
        name.clone()
    } else if let Some(id) = state.state.selected_table_id {
        format!("ID {}", id)
    } else {
        "Global (Not Selected)".to_string()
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
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.secondary)),
    );
    f.render_widget(profile_text, top_info_area);

    let active_field_rect = render_canvas(f, canvas_area, &state.editor, theme);
    let suggestions_anchor = if state.editor.mode() == canvas::AppMode::Edit {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
        })
    } else {
        None
    };

    let border_style_color = if script_preview_selected {
        theme.highlight
    } else {
        theme.secondary
    };
    let title_style = if script_preview_selected {
        Style::default()
            .fg(theme.highlight)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.fg)
    };
    let block = Block::default()
        .title(Span::styled("Script Preview", title_style))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_style_color));
    let script_preview_text = state.script_editor.text();
    let preview_body = if script_preview_text.is_empty() {
        Paragraph::new(vec![
            Line::from(Span::styled(
                "Press Enter to open the script pane",
                Style::default().fg(theme.secondary),
            )),
            Line::from(Span::styled(
                "Use i/a inside the pane to enter insert mode",
                Style::default().fg(theme.secondary),
            )),
        ])
    } else {
        Paragraph::new(script_preview_text)
    };
    f.render_widget(
        preview_body.block(block).wrap(Wrap { trim: false }),
        script_content_area,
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
        matches!(focus_query.current, Some(FocusTarget::Button(idx)) if idx == AddLogicButton::Save.index()),
        theme,
    );
    render_button(
        f,
        button_chunks[1],
        "Cancel",
        matches!(focus_query.current, Some(FocusTarget::Button(idx)) if idx == AddLogicButton::Cancel.index()),
        theme,
    );

    suggestions_anchor
}
