// src/buffer/ui.rs

use crate::buffer::functions::get_view_layer;
use crate::buffer::state::{AppView, BufferState};
use crate::config::colors::themes::Theme;
use crate::editor_instance::EditorInstanceId;
use crate::state::app::state::AppState;
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::Modifier,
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
    let active_style = theme
        .bufferline_active
        .remove_modifier(Modifier::UNDERLINED);
    let inactive_style = theme.bufferline.remove_modifier(Modifier::UNDERLINED);
    let background_style = theme
        .bufferline_background
        .remove_modifier(Modifier::UNDERLINED);
    let dirty_style = inactive_style
        .patch(theme.warning)
        .remove_modifier(Modifier::UNDERLINED)
        .add_modifier(Modifier::BOLD);

    // --- Determine Active Layer ---
    let active_layer = match buffer_state.history.get(buffer_state.active_index) {
        Some(view) => get_view_layer(view),
        None => 1,
    };

    // --- Create Spans ---
    let mut spans = Vec::new();
    let mut current_width = 0;

    let current_table_name = app_state.current_view_table_name.as_deref();

    'buffers: for (original_index, view) in buffer_state.history.iter().enumerate() {
        // Filter: Only process views matching the active layer
        if get_view_layer(view) != active_layer {
            continue;
        }

        let is_active = original_index == buffer_state.active_index;
        let is_search = app_state
            .form_search
            .as_ref()
            .is_some_and(|session| &session.view == view);
        let buffer_name = if is_search {
            format!(
                "{}:search",
                view.form_path()
                    .unwrap_or_default()
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
            )
        } else {
            view.display_name_with_context(current_table_name)
        };
        let form_position = match view {
            AppView::Form(path) => app_state
                .form_state_for_instance_ref(&EditorInstanceId::canonical(path.clone()))
                .map(|form| form.current_position),
            AppView::FormBuffer { path, key } => app_state
                .form_state_for_instance_ref(&EditorInstanceId::for_pane(
                    path.clone(),
                    PaneId(*key),
                ))
                .map(|form| form.current_position),
            _ => None,
        };
        if let Some(path) = view.form_path().filter(|_| !is_search) {
            let mut positions = app_state.form_draft_positions_for_path(path);
            if let Some(position) = form_position {
                if !positions.contains(&position) {
                    positions.push(position);
                    positions.sort_unstable();
                }
            }

            if !positions.is_empty() && form_position.is_some() {
                for position in positions {
                    let (buffer_text, text_style) = if form_position == Some(position) {
                        let text_style = if is_active {
                            active_style
                        } else {
                            inactive_style
                        };
                        (format!(" {} ", buffer_name), text_style)
                    } else {
                        (format!(" {}:{} ", buffer_name, position), dirty_style)
                    };
                    let text_width = UnicodeWidthStr::width(buffer_text.as_str());
                    if current_width + text_width > area.width as usize {
                        break 'buffers;
                    }

                    spans.push(Span::styled(buffer_text, text_style));
                    current_width += text_width;
                }
                continue;
            }
        }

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
        } else {
            inactive_style
        };
        spans.push(Span::styled(buffer_text, text_style));
        current_width += text_width;

        if let Some(path) = view.form_path().filter(|_| !is_search) {
            for position in app_state.form_draft_positions_for_path(path) {
                if form_position == Some(position) {
                    continue;
                }

                let draft_buffer_text = format!(" {}:{} ", buffer_name, position);
                let draft_text_width = UnicodeWidthStr::width(draft_buffer_text.as_str());
                if current_width + draft_text_width > area.width as usize {
                    break 'buffers;
                }

                spans.push(Span::styled(draft_buffer_text, dirty_style));
                current_width += draft_text_width;
            }
        }
    }

    // --- Filler Span ---
    let remaining_width = area.width.saturating_sub(current_width as u16);
    if !spans.is_empty() || remaining_width > 0 {
        spans.push(Span::styled(
            " ".repeat(remaining_width as usize),
            background_style,
        ));
    }

    // --- Render ---
    let buffer_line = Line::from(spans);
    let paragraph = Paragraph::new(buffer_line)
        .style(background_style)
        .alignment(Alignment::Left);
    f.render_widget(paragraph, area);
}
