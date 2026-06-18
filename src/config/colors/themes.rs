// src/config/colors/themes.rs
use anyhow::{Context, Result};
use ratatui::style::{Color, Modifier, Style};
use std::path::{Path, PathBuf};
use tui_pages::ThemeLoader;

// ---------------------------------------------------------------------------
// Fallback helpers — used when the raw Helix theme doesn't cover a scope.
// ---------------------------------------------------------------------------

/// Return the first non-default `Style` found by trying `scopes` against the
/// raw Helix theme via dot-fallback [`tui_pages::Theme::try_get`].
fn style_from_scopes(theme: &tui_pages::Theme, scopes: &[&str]) -> Style {
    let mut style = Style::default();
    for scope in scopes {
        if let Some(found) = theme.try_get(scope) {
            style = style.patch(found);
            if style.fg.is_some() && style.bg.is_some() {
                break;
            }
        }
    }
    style
}

// ---------------------------------------------------------------------------
// ClientCanvasTheme — connects `CanvasTheme` to Helix scopes.
// ---------------------------------------------------------------------------

/// Implements [`tui_pages::canvas::CanvasTheme`] for the client by mapping
/// each canvas role to one or more Helix scope names.
#[derive(Debug, Clone)]
pub struct ClientCanvasTheme {
    pub background: Style,
    pub label: Style,
    pub input: Style,
    pub input_active: Style,
    pub selection: Style,
    pub completion: Style,
    pub suggestions: Style,
    pub suggestion_selected: Style,
    pub warning: Style,
    pub border: Style,
    pub border_active: Style,
}

impl tui_pages::canvas::CanvasTheme for ClientCanvasTheme {
    fn background(&self) -> Style {
        self.background
    }
    fn label(&self) -> Style {
        self.label
    }
    fn input(&self) -> Style {
        self.input
    }
    fn input_active(&self) -> Style {
        self.input_active
    }
    fn selection(&self) -> Style {
        self.selection
    }
    fn completion(&self) -> Style {
        self.completion
    }
    fn suggestions(&self) -> Style {
        self.suggestions
    }
    fn suggestion_selected(&self) -> Style {
        self.suggestion_selected
    }
    fn warning(&self) -> Style {
        self.warning
    }
    fn border(&self) -> Style {
        self.border
    }
    fn border_active(&self) -> Style {
        self.border_active
    }
}

impl ClientCanvasTheme {
    fn from_helix_theme(theme: &tui_pages::Theme) -> Self {
        Self {
            background: style_from_scopes(theme, &["ui.background"]),
            label: style_from_scopes(theme, &["ui.linenr", "ui.virtual", "ui.text"]),
            input: style_from_scopes(theme, &["ui.text"]),
            input_active: style_from_scopes(theme, &["ui.text.focus", "ui.cursorline.primary"]),
            selection: style_from_scopes(theme, &["ui.selection"]),
            completion: style_from_scopes(theme, &["ui.virtual", "comment"]),
            suggestions: style_from_scopes(theme, &["ui.menu"]),
            suggestion_selected: style_from_scopes(theme, &["ui.menu.selected"]),
            warning: style_from_scopes(theme, &["warning", "diagnostic.warning"]),
            border: style_from_scopes(theme, &["ui.window"]),
            border_active: style_from_scopes(
                theme,
                &["ui.cursor.primary.normal", "ui.text.focus"],
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// Client Theme — the semantic source of truth.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Theme {
    /// The underlying Helix theme (scopes → ratatui Style), kept for
    /// introspection / debugging.
    pub raw: tui_pages::Theme,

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

    // --- Status area ---
    pub statusline: Style,
    pub statusline_mode: Style,
    pub commandline: Style,

    // --- Controls ---
    pub button: Style,
    pub button_active: Style,

    // --- Semantics ---
    pub warning: Style,
    pub error: Style,
    pub success: Style,

    // --- Canvas ---
    pub canvas: ClientCanvasTheme,
}

impl Theme {
    // ------------------------------------------------------------------
    // Constructors
    // ------------------------------------------------------------------

    pub fn load(theme_ref: &str) -> Result<Self> {
        let theme_dir = Self::theme_dir();
        let loader = ThemeLoader::new(Self::theme_dirs());
        let path = Path::new(theme_ref);
        let parsed = if path.components().count() > 1 || path.extension().is_some() {
            let theme_path = if path.is_absolute() {
                path.to_path_buf()
            } else if path.components().count() == 1 {
                theme_dir.join(path)
            } else {
                Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
            };
            loader
                .load_path(&theme_path)
                .with_context(|| format!("failed to load theme file {}", theme_path.display()))?
        } else {
            loader
                .load(theme_ref)
                .with_context(|| format!("failed to load theme {theme_ref:?}"))?
        };

        Ok(Self::from_helix_theme(parsed))
    }

    fn theme_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("themes")
    }

    fn theme_dirs() -> Vec<PathBuf> {
        let mut dirs = vec![Self::theme_dir()];
        if let Some(config_dir) = dirs::config_dir() {
            dirs.push(config_dir.join("helix").join("themes"));
        }
        dirs
    }

    fn from_helix_theme(helix_theme: tui_pages::Theme) -> Self {
        let app_bg = style_from_scopes(&helix_theme, &["ui.background"]);
        let text = style_from_scopes(&helix_theme, &["ui.text"]);

        Self {
            canvas: ClientCanvasTheme::from_helix_theme(&helix_theme),

            // Surface
            app_bg,
            text,
            muted: style_from_scopes(
                &helix_theme,
                &["ui.linenr", "ui.virtual", "comment"],
            ),
            border: style_from_scopes(&helix_theme, &["ui.window"]),
            border_active: style_from_scopes(
                &helix_theme,
                &["ui.cursor.primary.normal", "ui.text.focus"],
            ),

            // Selection / item
            selection: style_from_scopes(&helix_theme, &["ui.selection"]),
            active_item: style_from_scopes(
                &helix_theme,
                &["ui.menu.selected", "ui.selection"],
            ),
            inactive_item: style_from_scopes(&helix_theme, &["ui.menu", "ui.text"]),

            // Status area
            statusline: style_from_scopes(&helix_theme, &["ui.statusline"]),
            statusline_mode: style_from_scopes(
                &helix_theme,
                &[
                    "ui.statusline.normal",
                    "ui.statusline.insert",
                    "ui.statusline.select",
                ],
            ),
            commandline: style_from_scopes(
                &helix_theme,
                &["ui.statusline", "ui.text"],
            ),

            // Controls
            button: style_from_scopes(&helix_theme, &["ui.menu", "ui.text"]),
            button_active: style_from_scopes(
                &helix_theme,
                &["ui.menu.selected", "ui.selection"],
            ),

            // Semantics
            warning: style_from_scopes(&helix_theme, &["warning", "diagnostic.warning"]),
            error: style_from_scopes(
                &helix_theme,
                &["error", "diagnostic.error"],
            ),
            success: style_from_scopes(
                &helix_theme,
                &["diagnostic.hint", "info"],
            ),

            raw: helix_theme,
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
            statusline: white.bg(Color::Rgb(30, 30, 30)),
            statusline_mode: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(152, 195, 121))
                .add_modifier(Modifier::BOLD),
            commandline: Style::default()
                .fg(Color::Gray)
                .bg(Color::Rgb(250, 250, 250)),
            button: Style::default().fg(Color::Rgb(60, 60, 60)),
            button_active: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(60, 120, 215)),
            warning: Style::default().fg(Color::Rgb(200, 140, 0)),
            error: Style::default().fg(Color::Red),
            success: Style::default().fg(Color::Rgb(0, 140, 80)),
            canvas: ClientCanvasTheme::builtin_dark(), // dark canvas for contrast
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
            statusline: Style::default().bg(Color::Rgb(40, 40, 40)),
            statusline_mode: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(152, 195, 121))
                .add_modifier(Modifier::BOLD),
            commandline: Style::default()
                .fg(Color::Gray)
                .bg(Color::Rgb(25, 25, 25)),
            button: white,
            button_active: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(255, 215, 0)),
            warning: Style::default().fg(Color::Rgb(255, 180, 0)),
            error: Style::default().fg(Color::Rgb(255, 80, 80)),
            success: Style::default().fg(Color::Rgb(80, 220, 100)),
            canvas: ClientCanvasTheme::builtin_dark(),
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
            app_bg: Style::default().bg(Color::White),
            text: black,
            muted: Style::default().fg(Color::DarkGray),
            border: Style::default().fg(Color::Black),
            border_active: Style::default()
                .fg(Color::Blue)
                .add_modifier(Modifier::BOLD),
            selection: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(0, 0, 180)),
            active_item: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(0, 0, 180)),
            inactive_item: black,
            statusline: Style::default()
                .bg(Color::Rgb(240, 240, 240))
                .fg(Color::Black),
            statusline_mode: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(0, 128, 0)),
            commandline: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(250, 250, 250)),
            button: black,
            button_active: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(0, 0, 180)),
            warning: Style::default().fg(Color::Rgb(180, 100, 0)),
            error: Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            success: Style::default().fg(Color::Rgb(0, 120, 0)),
            canvas: ClientCanvasTheme::builtin_high_contrast(),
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

// ---------------------------------------------------------------------------
// ClientCanvasTheme built-in fallbacks
// ---------------------------------------------------------------------------

impl ClientCanvasTheme {
    fn builtin_dark() -> Self {
        Self {
            background: Style::default().bg(Color::Rgb(30, 30, 30)),
            label: Style::default().fg(Color::Gray),
            input: Style::default().fg(Color::White),
            input_active: Style::default().fg(Color::White),
            selection: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(60, 120, 215))
                .add_modifier(Modifier::BOLD),
            completion: Style::default().fg(Color::DarkGray),
            suggestions: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(40, 40, 40)),
            suggestion_selected: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(255, 215, 0))
                .add_modifier(Modifier::BOLD),
            warning: Style::default().fg(Color::Rgb(255, 80, 80)),
            border: Style::default().fg(Color::DarkGray),
            border_active: Style::default().fg(Color::Cyan),
        }
    }

    fn builtin_high_contrast() -> Self {
        Self {
            background: Style::default().bg(Color::White),
            label: Style::default().fg(Color::DarkGray),
            input: Style::default().fg(Color::Black),
            input_active: Style::default().fg(Color::Black),
            selection: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(0, 0, 180)),
            completion: Style::default().fg(Color::Gray),
            suggestions: Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(245, 245, 245)),
            suggestion_selected: Style::default()
                .fg(Color::White)
                .bg(Color::Rgb(0, 0, 180))
                .add_modifier(Modifier::BOLD),
            warning: Style::default().fg(Color::Red),
            border: Style::default().fg(Color::Black),
            border_active: Style::default()
                .fg(Color::Blue)
                .add_modifier(Modifier::BOLD),
        }
    }
}
