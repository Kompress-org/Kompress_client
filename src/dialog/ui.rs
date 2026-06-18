// src/dialog/ui.rs

use crate::config::colors::themes::Theme;
use crate::dialog::state::DialogData;
use crate::focus_manager::{FocusQuery, FocusTarget};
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

    let dialog_theme = DialogTheme::from_theme_styles(&theme.styles);

    tui_pages::render_dialog(f, area, dialog, dialog_active_button_index, &dialog_theme);
}
