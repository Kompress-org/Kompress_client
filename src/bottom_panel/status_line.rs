// client/src/components/common/status_line.rs
use crate::config::colors::themes::Theme;
#[cfg(not(feature = "ui-debug"))]
use crate::navigation::Page;
use crate::navigation::Router;
use crate::state::app::state::AppState;
#[cfg(not(feature = "ui-debug"))]
use ratatui::text::{Line, Span};
use ratatui::{
    Frame,
    layout::Rect,
    widgets::{Block, Paragraph},
};
#[cfg(feature = "ui-debug")]
use ratatui::{text::Text, widgets::Wrap};
#[cfg(not(feature = "ui-debug"))]
use std::path::Path;
#[cfg(not(feature = "ui-debug"))]
use std::time::{SystemTime, UNIX_EPOCH};
#[cfg(not(feature = "ui-debug"))]
use unicode_width::UnicodeWidthStr;

#[cfg(not(feature = "ui-debug"))]
const SPINNER_FRAMES: [&str; 8] = ["⢿", "⣻", "⣽", "⣾", "⣷", "⣯", "⣟", "⡿"];
#[cfg(not(feature = "ui-debug"))]
const SPINNER_GAP: &str = " ";
#[cfg(not(feature = "ui-debug"))]
const HIDDEN_SPINNER: &str = " ";
#[cfg(not(feature = "ui-debug"))]
const EMPTY_MODE_LABEL: &str = "   ";
#[cfg(not(feature = "ui-debug"))]
const UNSAVED_MARKER: &str = "[+]";
#[cfg(not(feature = "ui-debug"))]
const UNSAVED_MARKER_GAP: &str = " ";
#[cfg(not(feature = "ui-debug"))]
const RIGHT_PADDING: &str = "  ";

#[cfg(not(feature = "ui-debug"))]
fn current_spinner_frame() -> &'static str {
    let frame_index = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| ((duration.as_millis() / 100) as usize) % SPINNER_FRAMES.len())
        .unwrap_or(0);
    SPINNER_FRAMES[frame_index]
}

#[cfg(not(feature = "ui-debug"))]
fn current_mode_label(app_state: &AppState, router: &Router) -> &'static str {
    if let Page::Form(path) = &router.current {
        if let Some(editor) = app_state.editor_for_path_ref(path) {
            return match editor.mode() {
                tui_pages::canvas::AppMode::Ins => "INS",
                tui_pages::canvas::AppMode::Nor => "NOR",
                tui_pages::canvas::AppMode::Sel => "SEL",
                _ => EMPTY_MODE_LABEL,
            };
        }
    }

    EMPTY_MODE_LABEL
}

#[cfg(not(feature = "ui-debug"))]
fn current_unsaved_marker(app_state: &AppState, router: &Router) -> &'static str {
    if let Page::Form(path) = &router.current {
        if app_state
            .editor_for_path_ref(path)
            .map(|editor| editor.data_provider().has_unsaved_changes())
            .unwrap_or(false)
        {
            return UNSAVED_MARKER;
        }
    }

    ""
}

#[cfg(not(feature = "ui-debug"))]
fn current_canvas_status(app_state: &AppState, router: &Router) -> Option<String> {
    let Page::Form(path) = &router.current else {
        return None;
    };
    let status = tui_pages::canvas_status(app_state.editor_for_path_ref(path)?);
    Some(format!(
        "{} sel  {}:{}",
        status.cursor_count, status.line, status.selection_length
    ))
}

pub fn render_status_line(
    f: &mut Frame,
    area: Rect,
    current_dir: &str,
    theme: &Theme,
    current_fps: f64,
    app_state: &AppState,
    router: &Router,
    dialog_is_loading: bool,
) {
    #[cfg(feature = "ui-debug")]
    {
        let _ = (current_dir, current_fps, router);
        if let Some(debug_state) = &app_state.debug_state {
            let paragraph = if debug_state.is_error {
                let error_text = Text::from(debug_state.displayed_message.clone());
                Paragraph::new(error_text)
                    .wrap(Wrap { trim: true })
                    .style(theme.error)
            } else {
                Paragraph::new(debug_state.displayed_message.as_str()).style(theme.border_active)
            };
            f.render_widget(paragraph, area);
        } else {
            f.render_widget(Block::default().style(theme.statusline), area);
            let paragraph = Paragraph::new("");
            f.render_widget(paragraph, area);
        }
    }

    #[cfg(not(feature = "ui-debug"))]
    {
        let show_spinner = dialog_is_loading || app_state.forms_runtime.has_pending_work();
        let spinner_text = if show_spinner {
            current_spinner_frame()
        } else {
            HIDDEN_SPINNER
        };
        let mode_text = current_mode_label(app_state, router);
        let unsaved_marker = current_unsaved_marker(app_state, router);
        let canvas_status = current_canvas_status(app_state, router);

        let home_dir = dirs::home_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let display_dir = if current_dir.starts_with(&home_dir) {
            current_dir.replacen(&home_dir, "~", 1)
        } else {
            current_dir.to_string()
        };

        let available_width = area.width as usize;
        let spinner_width = UnicodeWidthStr::width(spinner_text);
        let spinner_gap_width = UnicodeWidthStr::width(SPINNER_GAP);
        let mode_width = UnicodeWidthStr::width(mode_text);
        let unsaved_marker_width = UnicodeWidthStr::width(unsaved_marker);
        let unsaved_marker_gap_width = if unsaved_marker.is_empty() {
            0
        } else {
            UnicodeWidthStr::width(UNSAVED_MARKER_GAP)
        };
        let canvas_status_width = canvas_status
            .as_deref()
            .map(UnicodeWidthStr::width)
            .unwrap_or(0);
        let fps_text = format!("{:.0} FPS", current_fps);
        let fps_width = UnicodeWidthStr::width(fps_text.as_str());
        let separator = " | ";
        let separator_width = UnicodeWidthStr::width(separator);

        let left_section_width = spinner_width + spinner_gap_width + mode_width + separator_width;
        let right_padding_width = UnicodeWidthStr::width(RIGHT_PADDING);
        let right_section_width_without_fps = canvas_status_width + right_padding_width;
        let right_section_width_with_fps =
            right_section_width_without_fps + separator_width + fps_width;

        let unsaved_section_width = unsaved_marker_gap_width + unsaved_marker_width;
        let fixed_width_with_fps =
            left_section_width + unsaved_section_width + right_section_width_with_fps;

        let show_fps = fixed_width_with_fps <= available_width;
        let right_section_width = if show_fps {
            right_section_width_with_fps
        } else {
            right_section_width_without_fps
        };

        let remaining_width_for_dir = available_width
            .saturating_sub(left_section_width + unsaved_section_width + right_section_width);

        let dir_display_text_str =
            if UnicodeWidthStr::width(display_dir.as_str()) <= remaining_width_for_dir {
                display_dir
            } else {
                let dir_name = Path::new(current_dir)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(current_dir);
                if UnicodeWidthStr::width(dir_name) <= remaining_width_for_dir {
                    dir_name.to_string()
                } else {
                    dir_name
                        .chars()
                        .take(remaining_width_for_dir)
                        .collect::<String>()
                }
            };

        let dir_width = UnicodeWidthStr::width(dir_display_text_str.as_str());

        f.render_widget(Block::default().style(theme.statusline), area);

        let line = Line::from(vec![
            Span::styled(spinner_text, theme.text),
            Span::styled(SPINNER_GAP, theme.text),
            Span::styled(mode_text, theme.text),
            Span::styled(separator, theme.text),
            Span::styled(dir_display_text_str.as_str(), theme.text),
        ]);

        let mut line_spans: Vec<Span> = line.spans.into_iter().collect();

        if !unsaved_marker.is_empty() {
            line_spans.push(Span::styled(UNSAVED_MARKER_GAP, theme.text));
            line_spans.push(Span::styled(unsaved_marker, theme.text));
        }

        if show_fps {
            line_spans.push(Span::styled(separator, theme.text));
            line_spans.push(Span::styled(fps_text.as_str(), theme.text));
        }

        let current_content_width = spinner_width
            + spinner_gap_width
            + mode_width
            + separator_width
            + dir_width
            + unsaved_marker_gap_width
            + unsaved_marker_width
            + canvas_status_width
            + if show_fps {
                separator_width + fps_width
            } else {
                0
            }
            + right_padding_width;

        let padding_needed = available_width.saturating_sub(current_content_width);
        if padding_needed > 0 {
            line_spans.push(Span::styled(" ".repeat(padding_needed), theme.text));
        }

        if let Some(canvas_status) = canvas_status {
            line_spans.push(Span::styled(canvas_status, theme.text));
        }

        line_spans.push(Span::styled(RIGHT_PADDING, theme.text));

        let paragraph = Paragraph::new(Line::from(line_spans));
        f.render_widget(paragraph, area);
    }
}
