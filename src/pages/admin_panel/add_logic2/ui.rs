use crate::components::common::autocomplete;
use crate::components::common::text_editor::TextEditor;
use crate::config::binds::config::EditorKeybindingMode;
use crate::config::colors::themes::Theme;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::admin_panel::add_logic2::data::AddLogicState;
use crate::pages::admin_panel::add_logic2::state::{AddLogic2Button, AddLogic2State};
use crate::state::app::state::AppState;
use crate::ui::overlay::CanvasSuggestionsOverlayAnchor;
use canvas::render_canvas;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};

const SCRIPT_PREVIEW_FIELD_INDEX: usize = AddLogicState::INPUT_FIELD_COUNT;

pub fn render_add_logic2(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddLogic2State,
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

    let script_preview_focused = matches!(
        focus_query.current,
        Some(FocusTarget::CanvasField(field)) if field == SCRIPT_PREVIEW_FIELD_INDEX
    );

    if state.script_editor_fullscreen {
        let mut editor_ref = state.state.script_content_editor.borrow_mut();

        let border_style_color = if TextEditor::is_vim_insert_mode(&state.state.vim_state) {
            theme.highlight
        } else {
            theme.secondary
        };

        editor_ref.set_cursor_line_style(Style::default());
        editor_ref.set_cursor_style(Style::default().add_modifier(Modifier::REVERSED));

        let script_title_hint = match state.state.editor_keybinding_mode {
            EditorKeybindingMode::Vim => {
                let vim_mode_status = TextEditor::get_vim_mode_status(&state.state.vim_state);
                format!("Script {}", vim_mode_status)
            }
            EditorKeybindingMode::Emacs | EditorKeybindingMode::Default => {
                if TextEditor::is_vim_insert_mode(&state.state.vim_state) {
                    "Script (Editing)".to_string()
                } else {
                    "Script".to_string()
                }
            }
        };

        editor_ref.set_block(
            Block::default()
                .title(Span::styled(
                    script_title_hint,
                    Style::default().fg(theme.fg),
                ))
                .title_alignment(Alignment::Center)
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(border_style_color)),
        );
        f.render_widget(&*editor_ref, inner_area);
        drop(editor_ref);

        if state.state.script_editor_autocomplete_active
            && !state.state.script_editor_suggestions.is_empty()
        {
            let current_cursor = {
                let editor_borrow = state.state.script_content_editor.borrow();
                editor_borrow.cursor()
            };
            let (cursor_line, cursor_col) = current_cursor;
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
                &state.state.script_editor_suggestions,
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

    {
        let mut editor_ref = state.state.script_content_editor.borrow_mut();
        editor_ref.set_cursor_line_style(Style::default());

        if script_preview_focused {
            editor_ref.set_cursor_style(Style::default().add_modifier(Modifier::REVERSED));
        } else {
            editor_ref.set_cursor_style(
                Style::default()
                    .add_modifier(Modifier::UNDERLINED)
                    .fg(theme.secondary),
            );
        }

        let border_style_color = if script_preview_focused {
            theme.highlight
        } else {
            theme.secondary
        };
        let title_style = if script_preview_focused {
            Style::default()
                .fg(theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg)
        };

        editor_ref.set_block(
            Block::default()
                .title(Span::styled("Script Preview", title_style))
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(border_style_color)),
        );
        f.render_widget(&*editor_ref, script_content_area);
    }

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
        matches!(focus_query.current, Some(FocusTarget::Button(idx)) if idx == AddLogic2Button::Save.index()),
        theme,
    );
    render_button(
        f,
        button_chunks[1],
        "Cancel",
        matches!(focus_query.current, Some(FocusTarget::Button(idx)) if idx == AddLogic2Button::Cancel.index()),
        theme,
    );

    suggestions_anchor
}
