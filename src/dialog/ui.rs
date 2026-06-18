// src/dialog/ui.rs

use crate::config::colors::themes::Theme;
use crate::dialog::state::DialogData;
use crate::focus_manager::{FocusQuery, FocusTarget};
use ratatui::{Frame, layout::Rect, style::Color};
use tui_pages::DialogTheme;

pub fn render_dialog(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    dialog: &DialogData,
    focus_query: &FocusQuery,
) {
    let dialog_active_button_index = match &focus_query.current {
        Some(FocusTarget::DialogButton(i)) => *i,
        _ => 0,
    };

    let fg = theme.text.fg.unwrap_or(Color::Reset);
    let dialog_theme = DialogTheme {
        background: theme.app_bg.bg.unwrap_or(Color::Reset),
        border: fg,
        border_active: fg,
        title: fg,
        text: fg,
        button: fg,
        button_active: theme.active_item.fg.unwrap_or(Color::Yellow),
    };

    tui_pages::render_dialog(f, area, dialog, dialog_active_button_index, &dialog_theme);
}
