// src/config/colors/themes.rs
use anyhow::{Context, Result};
use ratatui::style::Color;
use std::path::{Path, PathBuf};
use tui_pages::ThemeLoader;

#[derive(Debug, Clone)]
pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub accent: Color,
    pub secondary: Color,
    pub highlight: Color,
    pub warning: Color,
    pub border: Color,
    pub highlight_bg: Color,
}

impl Theme {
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

        Ok(Self::from_library_theme(&parsed))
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

    fn from_library_theme(theme: &tui_pages::Theme) -> Self {
        Self {
            bg: first_bg(theme, &["ui.background", "ui.statusline"]).unwrap_or(Color::Reset),
            fg: first_fg(theme, &["ui.text", "ui.statusline"]).unwrap_or(Color::Reset),
            accent: first_color(
                theme,
                &[
                    ("ui.cursor.primary.normal", ColorPart::Bg),
                    ("ui.cursor", ColorPart::Bg),
                    ("ui.text.focus", ColorPart::Fg),
                    ("info", ColorPart::Fg),
                    ("diagnostic.info", ColorPart::Fg),
                ],
            )
            .unwrap_or(Color::Cyan),
            secondary: first_fg(
                theme,
                &[
                    "ui.linenr",
                    "ui.virtual",
                    "ui.statusline.inactive",
                    "comment",
                ],
            )
            .unwrap_or(Color::Gray),
            highlight: first_color(
                theme,
                &[
                    ("ui.selection", ColorPart::Bg),
                    ("ui.cursorline.primary", ColorPart::Bg),
                    ("ui.cursorline", ColorPart::Bg),
                    ("ui.text.focus", ColorPart::Fg),
                ],
            )
            .unwrap_or(Color::Green),
            warning: first_fg(theme, &["warning", "diagnostic.warning"]).unwrap_or(Color::Red),
            border: first_fg(theme, &["ui.window", "ui.border", "ui.popup"])
                .unwrap_or(Color::DarkGray),
            highlight_bg: first_bg(
                theme,
                &["ui.selection", "ui.cursorline.primary", "ui.cursorline"],
            )
            .unwrap_or(Color::DarkGray),
        }
    }

    // Default light theme
    pub fn light() -> Self {
        Self {
            bg: Color::Rgb(245, 245, 245),        // Light gray
            fg: Color::Rgb(64, 64, 64),           // Dark gray
            accent: Color::Rgb(173, 216, 230),    // Pastel blue
            secondary: Color::Rgb(255, 165, 0),   // Orange for secondary
            highlight: Color::Rgb(152, 251, 152), // Pastel green
            warning: Color::Rgb(255, 182, 193),   // Pastel pink
            border: Color::Rgb(220, 220, 220),    // Light gray border
            highlight_bg: Color::Rgb(70, 70, 70), // Darker grey for highlight background
        }
    }

    // High-contrast dark theme
    pub fn dark() -> Self {
        Self {
            bg: Color::Rgb(30, 30, 30),              // Dark background
            fg: Color::Rgb(255, 255, 255),           // White text
            accent: Color::Rgb(0, 191, 255),         // Bright blue
            secondary: Color::Rgb(255, 215, 0),      // Gold for secondary
            highlight: Color::Rgb(50, 205, 50),      // Bright green
            warning: Color::Rgb(255, 99, 71),        // Bright red
            border: Color::Rgb(100, 100, 100),       // Medium gray border
            highlight_bg: Color::Rgb(180, 180, 180), // Lighter grey for highlight background
        }
    }

    // High-contrast light theme
    pub fn high_contrast() -> Self {
        Self {
            bg: Color::Rgb(255, 255, 255),           // White background
            fg: Color::Rgb(0, 0, 0),                 // Black text
            accent: Color::Rgb(0, 0, 255),           // Blue
            secondary: Color::Rgb(255, 140, 0),      // Dark orange for secondary
            highlight: Color::Rgb(0, 128, 0),        // Green
            warning: Color::Rgb(255, 0, 0),          // Red
            border: Color::Rgb(0, 0, 0),             // Black border
            highlight_bg: Color::Rgb(180, 180, 180), // Lighter grey for highlight background
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light() // Default to light theme
    }
}

fn color_fg(theme: &tui_pages::Theme, scope: &str) -> Option<Color> {
    theme.try_get(scope).and_then(|style| style.fg)
}

fn color_bg(theme: &tui_pages::Theme, scope: &str) -> Option<Color> {
    theme.try_get(scope).and_then(|style| style.bg)
}

fn first_fg(theme: &tui_pages::Theme, scopes: &[&str]) -> Option<Color> {
    scopes.iter().find_map(|scope| color_fg(theme, scope))
}

fn first_bg(theme: &tui_pages::Theme, scopes: &[&str]) -> Option<Color> {
    scopes.iter().find_map(|scope| color_bg(theme, scope))
}

#[derive(Clone, Copy)]
enum ColorPart {
    Fg,
    Bg,
}

fn first_color(theme: &tui_pages::Theme, scopes: &[(&str, ColorPart)]) -> Option<Color> {
    scopes.iter().find_map(|(scope, part)| match part {
        ColorPart::Fg => color_fg(theme, scope),
        ColorPart::Bg => color_bg(theme, scope),
    })
}
