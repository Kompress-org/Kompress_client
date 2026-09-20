// src/config/colors/themes.rs
use ratatui::style::{Color, Modifier, Style};
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Client Theme — the semantic source of truth.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Theme {
    /// The underlying Helix theme (scopes → ratatui Style), kept for
    /// introspection / debugging.
    pub raw: tui_pages::Theme,

    /// Cached typed Helix UI role styles, used to derive dialog/picker
    /// themes and for any component that benefits from semantic roles.
    pub styles: tui_pages::ThemeStyles,

    // --- Surface ---
    pub app_bg: Style,
    pub text: Style,
    pub muted: Style,
    pub border: Style,
    pub border_active: Style,

    // --- Selection / item ---
    pub selection: Style,
    pub active_item: Style,
    pub inactive_item: Style,
    pub focused_item: Style,

    pub bufferline: Style,
    pub bufferline_active: Style,
    pub bufferline_background: Style,

    // --- Status area ---
    pub statusline: Style,
    pub statusline_mode: Style,
    pub commandline: Style,

    // --- Semantics ---
    pub warning: Style,
    pub error: Style,
    pub success: Style,
}

impl Theme {
    // ------------------------------------------------------------------
    // Constructors
    // ------------------------------------------------------------------

    pub fn theme_dir() -> PathBuf {
        crate::config::storage::ClientPaths::discover()
            .map(|paths| paths.themes_dir())
            .unwrap_or_else(|_| PathBuf::from("runtime/themes"))
    }

    pub fn from_theme_manager(manager: &tui_pages::ThemeManager) -> Self {
        let helix_theme = manager.current().clone();
        let styles = manager.styles().clone();
        let app_bg = styles.background;
        let text = styles.text;

        Self {
            // Surface
            app_bg,
            text,
            muted: styles.muted,
            border: styles.window,
            border_active: Style::default().fg(
                styles.text_focus.fg
                    .or(styles.window.fg)
                    .or(text.fg)
                    .or(app_bg.fg)
                    .unwrap_or(Color::Reset),
            ),

            // Selection / item
            selection: styles.selection,
            active_item: styles.menu_selected,
            inactive_item: styles.text.patch(styles.menu),
            focused_item: app_bg.patch(text).patch(styles.text_focus),

            bufferline: helix_theme
                .try_get("ui.bufferline")
                .unwrap_or_else(|| helix_theme.get("ui.statusline.inactive")),
            bufferline_active: helix_theme
                .try_get("ui.bufferline.active")
                .unwrap_or_else(|| helix_theme.get("ui.statusline.active")),
            bufferline_background: app_bg.patch(text).patch(
                helix_theme
                    .try_get("ui.bufferline.background")
                    .unwrap_or_else(|| helix_theme.get("ui.statusline")),
            ),

            // Status area
            statusline: styles.statusline,
            statusline_mode: styles.statusline_normal,
            commandline: styles.text.patch(styles.statusline),

            // Semantics
            warning: styles.warning,
            error: styles.error,
            success: styles.success,

            raw: helix_theme,
            styles,
        }
    }

    // ------------------------------------------------------------------
    // Built-in fallback themes
    // ------------------------------------------------------------------

    /// Fallback light theme styled inline (no Helix theme available).
    fn builtin_light() -> Self {
        let black = Style::default().fg(Color::Black);
        let white = Style::default().fg(Color::White);
        Self {
            raw: tui_pages::Theme::empty(),
            styles: tui_pages::ThemeStyles::default(),
            app_bg: Style::default().bg(Color::Rgb(245, 245, 245)),
            text: black,
            muted: Style::default().fg(Color::Gray),
            border: Style::default().fg(Color::DarkGray),
            border_active: Style::default().fg(Color::Blue),
            selection: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(60, 120, 215))
                .add_modifier(Modifier::BOLD),
            active_item: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(180, 200, 240)),
            inactive_item: black,
            focused_item: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(60, 120, 215)),
            bufferline: black,
            bufferline_active: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(180, 200, 240)),
            bufferline_background: black.bg(Color::Rgb(245, 245, 245)),
            statusline: white.bg(Color::Rgb(30, 30, 30)),
            statusline_mode: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(152, 195, 121))
                .add_modifier(Modifier::BOLD),
            commandline: Style::default()
                .fg(Color::Gray)
                .bg(Color::Rgb(250, 250, 250)),
            warning: Style::default().fg(Color::Rgb(200, 140, 0)),
            error: Style::default().fg(Color::Red),
            success: Style::default().fg(Color::Rgb(0, 140, 80)),
        }
    }

    pub fn light() -> Self {
        Self::builtin_light()
    }

    /// Fallback dark theme styled inline.
    fn builtin_dark() -> Self {
        let white = Style::default().fg(Color::White);
        Self {
            raw: tui_pages::Theme::empty(),
            styles: tui_pages::ThemeStyles::default(),
            app_bg: Style::default().bg(Color::Rgb(30, 30, 30)),
            text: white,
            muted: Style::default().fg(Color::Gray),
            border: Style::default().fg(Color::DarkGray),
            border_active: Style::default().fg(Color::Cyan),
            selection: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(60, 120, 215))
                .add_modifier(Modifier::BOLD),
            active_item: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(255, 215, 0)),
            inactive_item: Style::default().fg(Color::Gray),
            focused_item: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(60, 120, 215)),
            bufferline: Style::default().fg(Color::Gray),
            bufferline_active: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(255, 215, 0)),
            bufferline_background: white.bg(Color::Rgb(30, 30, 30)),
            statusline: Style::default().bg(Color::Rgb(40, 40, 40)),
            statusline_mode: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(152, 195, 121))
                .add_modifier(Modifier::BOLD),
            commandline: Style::default().fg(Color::Gray).bg(Color::Rgb(25, 25, 25)),
            warning: Style::default().fg(Color::Rgb(255, 180, 0)),
            error: Style::default().fg(Color::Rgb(255, 80, 80)),
            success: Style::default().fg(Color::Rgb(80, 220, 100)),
        }
    }

    pub fn dark() -> Self {
        Self::builtin_dark()
    }

    /// Fallback high-contrast light theme.
    fn builtin_high_contrast() -> Self {
        let black = Style::default().fg(Color::Black);
        Self {
            raw: tui_pages::Theme::empty(),
            styles: tui_pages::ThemeStyles::default(),
            app_bg: Style::default().bg(Color::White),
            text: black,
            muted: Style::default().fg(Color::DarkGray),
            border: Style::default().fg(Color::Black),
            border_active: Style::default()
                .fg(Color::Blue)
                .add_modifier(Modifier::BOLD),
            selection: Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 180)),
            active_item: Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 180)),
            inactive_item: black,
            focused_item: Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 180)),
            bufferline: black,
            bufferline_active: Style::default().fg(Color::White).bg(Color::Rgb(0, 0, 180)),
            bufferline_background: black.bg(Color::White),
            statusline: Style::default()
                .bg(Color::Rgb(240, 240, 240))
                .fg(Color::Black),
            statusline_mode: Style::default().fg(Color::White).bg(Color::Rgb(0, 128, 0)),
            commandline: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(250, 250, 250)),
            warning: Style::default().fg(Color::Rgb(180, 100, 0)),
            error: Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            success: Style::default().fg(Color::Rgb(0, 120, 0)),
        }
    }

    pub fn high_contrast() -> Self {
        Self::builtin_high_contrast()
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}
