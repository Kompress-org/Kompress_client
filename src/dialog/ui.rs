// src/dialog/ui.rs

use crate::components::common::render_dialog_button;
use crate::config::colors::themes::Theme;
use crate::dialog::state::DialogData;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::ui::handlers::context::DialogPurpose;
use ratatui::{Frame, layout::Rect};
use tui_pages::DialogTheme;

// The shared dialog sizes its body by explicit line breaks and clips overflow.
fn review_lines(message: &str, width: u16, height: u16) -> (Vec<String>, usize) {
    use unicode_width::UnicodeWidthChar;

    let width = (usize::from(width) * 60 / 100).max(20) - 4;
    let mut lines = vec![String::new()];
    let mut used = 0;
    for ch in message.chars() {
        let size = ch.width().unwrap_or(0);
        if ch == '\n' || used + size > width {
            lines.push(String::new());
            used = 0;
        }
        if ch != '\n' {
            lines.last_mut().unwrap().push(ch);
            used += size;
        }
    }
    (lines, usize::from(height.saturating_sub(7).max(1)))
}

pub(crate) fn scroll_review(focus: &mut crate::focus_manager::ClientFocusManager, down: bool) -> bool {
    use crate::focus_manager::FocusManagerExt;
    let Some(DialogPurpose::ReviewSave { offset }) = focus.get_dialog_purpose() else { return false; };
    let Some(mut data) = focus.get_dialog_data() else { return false; };
    let Ok((width, height)) = crossterm::terminal::size() else { return false; };
    let (lines, rows) = review_lines(&data.message, width, height);
    if lines.len() <= rows { return false; }
    let offset = offset.min(lines.len() - rows);
    let offset = if down { (offset + 1).min(lines.len() - rows) } else { offset.saturating_sub(1) };
    data.purpose = Some(DialogPurpose::ReviewSave { offset });
    focus.apply_client_focus_intent(crate::focus_manager::update_dialog(data));
    true
}

pub fn render_dialog(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    dialog: &DialogData,
    focus_query: &FocusQuery,
) {
    let dialog_active_button_index = match &focus_query.current {
        Some(FocusTarget::ModalItem(i)) => *i,
        _ => 0,
    };

    // Pick the right theme for the dialog's purpose so border, title, and text
    // use the semantic error / success colour when applicable.
    let dialog_theme = match dialog.purpose {
        Some(p) if p.is_error() => DialogTheme::error_styled(&theme.styles),
        Some(p) if p.is_success() => DialogTheme::success_styled(&theme.styles),
        _ => DialogTheme::from_theme_styles(&theme.styles),
    };

    let mut visible;
    let dialog = if let Some(DialogPurpose::ReviewSave { offset }) = dialog.purpose {
        let (lines, rows) = review_lines(&dialog.message, area.width, area.height);
        let start = offset.min(lines.len().saturating_sub(rows));
        let end = (start + rows).min(lines.len());
        visible = dialog.clone();
        visible.message = lines[start..end].join("\n");
        if lines.len() > rows {
            visible.title = format!("↑↓ {end}/{} {}", lines.len(), dialog.title);
        }
        &visible
    } else {
        dialog
    };

    tui_pages::render_dialog_with_button_renderer(
        f,
        area,
        dialog,
        dialog_active_button_index,
        &dialog_theme,
        &mut |f, area, label, focused, dialog_theme| {
            render_dialog_button(f, area, label, focused, theme, dialog_theme);
        },
    );
}
