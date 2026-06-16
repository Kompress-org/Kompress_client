// src/dialog/ui.rs

use crate::{
    config::colors::themes::Theme,
    dialog::state::DialogData,
    focus_manager::{FocusQuery, FocusTarget},
};
use ratatui::{Frame, layout::Rect};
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
        background: theme.bg,
        border: theme.border,
        border_active: theme.accent,
        title: theme.accent,
        text: theme.fg,
        button: theme.fg,
        button_active: theme.highlight,
    };

    tui_pages::render_dialog(f, area, dialog, dialog_active_button_index, &dialog_theme);
}
