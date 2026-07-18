use crate::config::colors::themes::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Modifier, Style},
    widgets::{Block, BorderType, Borders, Paragraph},
};

/// Renders a standard bordered button.
///
/// All visual decisions live here:
/// - Border: `Borders::ALL`, `BorderType::Rounded`, `theme.app_bg` colour.
/// - Label: centre-aligned.  Inactive uses `theme.text`.  Focused picks up the
///   foreground from `theme.active_item` (the menu-selected accent colour) and
///   adds `Modifier::BOLD`.  No background fill is ever applied.
pub fn render_button(f: &mut Frame, area: Rect, label: &str, focused: bool, theme: &Theme) {
    let style = if focused {
        // Accent colour from menu_selected (gold on dark, blue on light), bold.
        // Start from default() to avoid leaking active_item's background.
        Style::default()
            .fg(theme
                .active_item
                .fg
                .unwrap_or(theme.text.fg.unwrap_or_default()))
            .add_modifier(Modifier::BOLD)
    } else {
        theme.text
    };

    f.render_widget(
        Paragraph::new(label)
            .alignment(Alignment::Center)
            .style(style)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(theme.app_bg),
            ),
        area,
    );
}

pub fn render_dialog_button(
    f: &mut Frame,
    area: Rect,
    label: &str,
    focused: bool,
    theme: &Theme,
    dialog_theme: &tui_pages::DialogTheme,
) {
    let style = if focused {
        Style::default()
            .fg(theme
                .active_item
                .fg
                .unwrap_or(theme.text.fg.unwrap_or_default()))
            .add_modifier(Modifier::BOLD)
    } else {
        theme.text
    };

    let border_style = if focused {
        Style::default().fg(dialog_theme.border_active)
    } else {
        Style::default().fg(dialog_theme.border)
    };

    f.render_widget(
        Paragraph::new(label)
            .alignment(Alignment::Center)
            .style(style)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(border_style)
                    .style(theme.app_bg),
            ),
        area,
    );
}
