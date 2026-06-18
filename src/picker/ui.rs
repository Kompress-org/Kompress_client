// src/picker/ui.rs
//
// Thin rendering shims over `tui_pages::picker`. They map the client's rich
// `Theme` onto the library's `PickerTheme` and delegate; the actual layout and
// drawing live in the library.

use crate::config::colors::themes::Theme;
use crate::picker::PickerData;
use ratatui::{Frame, layout::Rect, style::Color};
use tui_pages::picker::PickerTheme;

fn picker_theme(theme: &Theme) -> PickerTheme {
    PickerTheme {
        background: theme.app_bg.bg.unwrap_or(Color::Reset),
        foreground: theme.text.fg.unwrap_or(Color::Reset),
        secondary: theme.muted.fg.unwrap_or(Color::Cyan),
        border: theme.border.fg.unwrap_or(Color::DarkGray),
    }
}

pub fn render_picker(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    picker: &mut PickerData,
    focused: bool,
) {
    tui_pages::picker::render_picker(f, area, &picker_theme(theme), picker, focused);
}

pub fn render_picker_with_custom_preview<F>(
    f: &mut Frame,
    area: Rect,
    theme: &Theme,
    picker: &mut PickerData,
    focused: bool,
    render_custom_preview: F,
) where
    F: FnOnce(&mut Frame, Rect, &PickerData),
{
    tui_pages::picker::render_picker_with_custom_preview(
        f,
        area,
        &picker_theme(theme),
        picker,
        focused,
        render_custom_preview,
    );
}
