//! Live preview for the `:theme` command.
//!
//! The running theme lives only in [`AppState`] — the configured theme is read
//! once at startup and never re-read — so a preview has to remember the theme
//! that was active when it started in order to undo itself.

use crate::state::app::state::AppState;

/// Remembers the theme to fall back to while a preview is in flight.
#[derive(Debug, Default)]
pub struct ThemePreview {
    baseline: Option<tui_pages::ThemeManager>,
}

/// Preview the theme named in the command bar, so `:theme <name>` shows its
/// effect before it is submitted. Anything else in the command bar restores the
/// theme that was active before the preview started.
pub fn sync(state: &mut AppState) {
    let text = state.interaction.command_input.text();
    let candidate = text
        .strip_prefix(&format!("{} ", super::ThemeCommand::NAME))
        .map(str::trim)
        .filter(|argument| !argument.is_empty())
        .and_then(|argument| {
            state
                .interaction
                .command_input
                .theme_names()
                .iter()
                .find(|name| name.eq_ignore_ascii_case(argument))
                .cloned()
        });

    match candidate {
        Some(name) => apply(state, &name),
        None => restore(state),
    }
}

/// Put back the theme that was active before the preview started.
pub fn restore(state: &mut AppState) {
    if let Some(baseline) = state.theme_preview.baseline.take() {
        state.restore_theme_manager(baseline);
    }
}

/// Keep the previewed theme — the user confirmed the command.
pub fn commit(state: &mut AppState) {
    state.theme_preview.baseline = None;
}

/// Apply `theme_ref`, remembering the theme that was active before the first
/// preview of this command-bar session. Errors are ignored: a half-typed name
/// simply leaves the current theme in place.
fn apply(state: &mut AppState, theme_ref: &str) {
    if current_name(state) == theme_ref {
        return;
    }
    let baseline = state.theme_manager.clone();
    if state.load_theme(theme_ref).is_ok() {
        state.theme_preview.baseline.get_or_insert(baseline);
    }
}

fn current_name(state: &AppState) -> &str {
    state.theme_manager.current().name()
}
