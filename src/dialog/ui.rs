// src/dialog/ui.rs

use crate::config::colors::themes::Theme;
use crate::components::common::render_dialog_button;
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

    // Pick the right theme for the dialog's purpose so border, title, and text
    // use the semantic error / success colour when applicable.
    let dialog_theme = match dialog.purpose {
        Some(p) if p.is_error() => DialogTheme::error_styled(&theme.styles),
        Some(p) if p.is_success() => DialogTheme::success_styled(&theme.styles),
        _ => DialogTheme::from_theme_styles(&theme.styles),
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
