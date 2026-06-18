// src/dialog/ui.rs

use crate::{
    config::colors::themes::Theme,
    dialog::state::DialogData,
    focus_manager::{FocusQuery, FocusTarget},
};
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
    let dialog_theme = DialogTheme {
        background: theme.app_bg.bg.unwrap_or(Color::Reset),
        border: theme.border.fg.unwrap_or(Color::DarkGray),
        border_active: theme.border_active.fg.unwrap_or(Color::Cyan),
        title: theme.border_active.fg.unwrap_or(Color::Cyan),
        text: theme.text.fg.unwrap_or(Color::Reset),
        button: theme.text.fg.unwrap_or(Color::Reset),
        button_active: theme.active_item.fg.unwrap_or(Color::Yellow),
    };

    tui_pages::render_dialog(f, area, dialog, dialog_active_button_index, &dialog_theme);
}
