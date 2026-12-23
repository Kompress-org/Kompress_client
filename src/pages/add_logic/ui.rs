use crate::components::{Pane, render_button};
use crate::config::binds::config::EditorKeybindingMode;
use crate::config::colors::themes::Theme;
use crate::focus_manager::SCRIPT_EDITOR;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::pages::add_logic::state::{AddLogicButton, AddLogicPageState, AddLogicSection};
use crate::state::app::state::AppState;
use crate::ui::overlay::{CanvasSuggestionsOverlayAnchor, CanvasSuggestionsOverlayTarget};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use tui_pages::canvas::{TextArea, render_canvas, render_canvas_without_cursor};

pub fn render_add_logic(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    _app_state: &AppState,
    state: &mut AddLogicPageState,
    focus_query: &FocusQuery,
) -> Option<CanvasSuggestionsOverlayAnchor> {
    let mut main_block = Block::default()
        .title(format!(" {} ", crate::tr!("add-logic-title")))
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.app_bg)
        .style(theme.app_bg);
    if state.state().adding_formula {
        main_block = main_block.title_bottom(crate::tr!("formula-new-records"));
    }
    let inner_area = main_block.inner(area);
    f.render_widget(main_block, area);

    let script_preview_selected = matches!(
        focus_query.current,
        Some(FocusTarget::Section(section))
            if section == AddLogicSection::ScriptPreview.id()
    );
    let script_editor_focused = matches!(
        focus_query.current,
        Some(FocusTarget::InternalComponent(field)) if field == SCRIPT_EDITOR
    );

    if state.script_editor_fullscreen && script_editor_focused {
        let border_style = if state.script_editor.mode() == tui_pages::canvas::AppMode::Ins {
            theme.border_active
        } else {
            theme.border
        };

        let script_title_hint = match state.state().editor_keybinding_mode {
            EditorKeybindingMode::Vim => match state.script_editor.mode() {
                tui_pages::canvas::AppMode::Ins => {
                    crate::tr!("add-logic-script-hint")
                }
                _ => crate::tr!("add-logic-script-hint"),
            },
            EditorKeybindingMode::Helix
            | EditorKeybindingMode::Emacs
            | EditorKeybindingMode::Vscode
            | EditorKeybindingMode::Default => {
                crate::tr!("add-logic-script-hint")
            }
        };

        let block = Pane::new(script_title_hint)
            .focused(script_editor_focused)
            .title_alignment(Alignment::Center)
            .border_style(border_style)
            .block(theme);
        let widget = TextArea::default().block(block.clone()).cursor_styles(
            theme.styles.cursor_normal,
            theme.styles.cursor_insert,
            theme.styles.cursor_select,
        );
        f.render_stateful_widget(widget, inner_area, &mut state.script_editor);
        let cursor_line = state.script_editor.current_field();
        let cursor_col = state.script_editor.display_cursor_position();
        let input_rect = Rect {
            x: (inner_area.x + 1 + cursor_col as u16).min(inner_area.right().saturating_sub(20)),
            y: (inner_area.y + 1 + cursor_line as u16).min(inner_area.bottom().saturating_sub(5)),
            width: 1,
            height: 1,
        };

        return Some(CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::AddLogicScriptEditor,
        });
    }

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Length(7),
            Constraint::Min(5),
            Constraint::Length(3),
        ])
        .split(inner_area);

    let top_info_area = main_chunks[0];
    let canvas_area = main_chunks[1];
    let script_content_area = main_chunks[2];
    let buttons_area = main_chunks[3];

    let table_label = if let Some(name) = &state.state().selected_table_name {
        name.clone()
    } else if let Some(id) = state.state().selected_table_id {
        format!("ID {}", id)
    } else {
        "Global (Not Selected)".to_string()
    };

    let profile_text = Paragraph::new(vec![
        Line::from(Span::styled(
            format!("Profile: {}", state.state().profile_name),
            theme.text,
        )),
        Line::from(Span::styled(format!("Table: {}", table_label), theme.text)),
        Line::from(Span::styled(
            format!("Target Column: {}", state.state().target_column),
            theme.text,
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(theme.app_bg),
    );
    f.render_widget(profile_text, top_info_area);

    let active_field_rect = if focus_query.is_on_canvas() {
        render_canvas(f, canvas_area, &state.editor, &theme.styles)
    } else {
        render_canvas_without_cursor(f, canvas_area, &state.editor, &theme.styles)
    };
    let suggestions_anchor = if state.editor.mode() == tui_pages::canvas::AppMode::Ins {
        active_field_rect.map(|input_rect| CanvasSuggestionsOverlayAnchor {
            frame_area: f.area(),
            input_rect,
            target: CanvasSuggestionsOverlayTarget::PrimaryEditor,
        })
    } else {
        None
    };

    let border_style = if script_preview_selected {
        theme.border_active
    } else {
        theme.border
    };
    let block = Pane::new(crate::tr!("add-logic-script-preview"))
        .selected(script_preview_selected)
        .border_style(border_style)
        .block(theme);
    let script_preview_text = state.script_editor.text();
    let preview_body = if script_preview_text.is_empty() {
        Paragraph::new(vec![
            Line::from(Span::styled(
                crate::tr!("add-logic-press-enter-pane"),
                theme.muted,
            )),
            Line::from(Span::styled(
                crate::tr!("add-logic-insert-mode-hint"),
                theme.muted,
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
            Constraint::Length(22),
            Constraint::Min(0),
        ])
        .split(buttons_area);

    render_button(
        f,
        button_chunks[0],
        &crate::tr!("common-save"),
        matches!(focus_query.current, Some(FocusTarget::Button(crate::focus_manager::Control::Button(idx))) if idx == AddLogicButton::Save.into()),
        theme,
    );
    render_button(
        f,
        button_chunks[1],
        &crate::tr!("common-cancel"),
        matches!(focus_query.current, Some(FocusTarget::Button(crate::focus_manager::Control::Button(idx))) if idx == AddLogicButton::Cancel.into()),
        theme,
    );

    let enforcement = if state.state().enforcement.is_strict() {
        crate::tr!("add-logic-enforcement-strict")
    } else {
        crate::tr!("add-logic-enforcement-overridable")
    };
    render_button(
        f,
        button_chunks[2],
        &enforcement,
        matches!(focus_query.current, Some(FocusTarget::Button(crate::focus_manager::Control::Button(idx))) if idx == AddLogicButton::Enforcement.into()),
        theme,
    );

    suggestions_anchor
}
