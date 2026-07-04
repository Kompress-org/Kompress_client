// src/buffer/ui.rs

use crate::buffer::functions::get_view_layer;
use crate::buffer::state::{AppView, BufferState};
use crate::config::colors::themes::Theme;
use crate::editor_instance::EditorInstanceId;
use crate::state::app::state::AppState;
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Color, Modifier},
    text::{Line, Span},
    widgets::Paragraph,
};
use tui_pages::PaneId;
use unicode_width::UnicodeWidthStr;

pub fn render_buffer_list(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    buffer_state: &BufferState,
    app_state: &AppState,
) {
    // --- Style Definitions ---
    let active_style = theme.active_item;
    let inactive_style = theme.inactive_item;

    // --- Determine Active Layer ---
    let active_layer = match buffer_state.history.get(buffer_state.active_index) {
        Some(view) => get_view_layer(view),
        None => 1,
    };

    // --- Create Spans ---
    let mut spans = Vec::new();
    let mut current_width = 0;

    let current_table_name = app_state.current_view_table_name.as_deref();

    for (original_index, view) in buffer_state.history.iter().enumerate() {
        // Filter: Only process views matching the active layer
        if get_view_layer(view) != active_layer {
            continue;
        }

        let is_active = original_index == buffer_state.active_index;
        let mut buffer_name = view.display_name_with_context(current_table_name);
        let form_info = match view {
            AppView::Form(path) => app_state
                .form_state_for_instance_ref(&EditorInstanceId::canonical(path.clone()))
                .map(|form| {
                    (
                        form.has_unsaved_changes(),
                        form.current_position,
                        form.total_count,
                    )
                }),
            AppView::FormBuffer { path, key } => app_state
                .form_state_for_instance_ref(&EditorInstanceId::for_pane(
                    path.clone(),
                    PaneId(*key),
                ))
                .map(|form| {
                    (
                        form.has_unsaved_changes(),
                        form.current_position,
                        form.total_count,
                    )
                }),
            _ => None,
        };
        let is_dirty_form = form_info
            .map(|(dirty, current_position, _)| {
                if dirty && !is_active {
                    buffer_name.push_str(&format!(":{}", current_position));
                }
                dirty
            })
            .unwrap_or(false)
            || view
                .form_path()
                .is_some_and(|path| app_state.has_form_drafts_for_path(path));
        let buffer_text = format!(" {} ", buffer_name);
        let text_width = UnicodeWidthStr::width(buffer_text.as_str());

        // Calculate width needed for this buffer (separator + text)
        let needed_width = text_width;
        if current_width + needed_width > area.width as usize {
            break;
        }

        // Add the buffer text itself
        let text_style = if is_active {
            active_style
        } else if is_dirty_form {
            let warning_color = theme
                .warning
                .bg
                .or(theme.warning.fg)
                .unwrap_or(Color::Yellow);
            let warning_text = theme.app_bg.bg.unwrap_or(Color::Black);
            inactive_style
                .fg(warning_text)
                .bg(warning_color)
                .add_modifier(Modifier::BOLD)
        } else {
            inactive_style
        };
        spans.push(Span::styled(buffer_text, text_style));
        current_width += text_width;
    }

    // --- Filler Span ---
    let remaining_width = area.width.saturating_sub(current_width as u16);
    if !spans.is_empty() || remaining_width > 0 {
        spans.push(Span::styled(
            " ".repeat(remaining_width as usize),
            inactive_style,
        ));
    }

    // --- Render ---
    let buffer_line = Line::from(spans);
    let paragraph = Paragraph::new(buffer_line).alignment(Alignment::Left);
    f.render_widget(paragraph, area);
}
