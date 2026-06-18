// src/dialog/ui.rs

use crate::{
    config::colors::themes::Theme,
    dialog::state::DialogData,
    focus_manager::{FocusQuery, FocusTarget},
    ui::handlers::context::DialogPurpose,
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
    let (border_color, text_color) = dialog
        .purpose
        .map(|p| match p {
            DialogPurpose::LoginFailed
            | DialogPurpose::RegisterFailed
            | DialogPurpose::SaveFormFailed
            | DialogPurpose::ExportFailed => {
                let c = theme.error.fg.unwrap_or(Color::Red);
                (c, c)
            }
            _ => {
                let c = theme.text.fg.unwrap_or(Color::Reset);
                (c, c)
            }
        })
        .unwrap_or_else(|| {
            let c = theme.text.fg.unwrap_or(Color::Reset);
            (c, c)
        });

    let dialog_theme = DialogTheme {
        background: theme.app_bg.bg.unwrap_or(Color::Reset),
        border: border_color,
        border_active: border_color,
        text: text_color,
        title: border_color,
        button: text_color,
        button_active: theme.active_item.fg.unwrap_or(Color::Yellow),
    };

    tui_pages::render_dialog(f, area, dialog, dialog_active_button_index, &dialog_theme);
}
