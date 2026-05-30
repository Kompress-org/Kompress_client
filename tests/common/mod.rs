// tests/common/mod.rs
// Test helpers for contract tests.
// Keep these test-local so the main codebase stays clean.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use client::config::binds::config::{
    ColorsConfig, CommandAliases, Config, EditorConfig, ModeKeybindings,
};
use client::state::app::state::AppState;
use std::collections::HashMap;

/// Create a KeyEvent for testing
pub fn key_event(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

/// Create a plain char KeyEvent (no modifiers)
pub fn char_key(c: char) -> KeyEvent {
    key_event(KeyCode::Char(c), KeyModifiers::empty())
}

/// Create a shift+char KeyEvent
pub fn shift_key(c: char) -> KeyEvent {
    key_event(KeyCode::Char(c), KeyModifiers::SHIFT)
}

pub fn config_with_bindings(configure: impl FnOnce(&mut ModeKeybindings)) -> Config {
    let mut keybindings = ModeKeybindings::default();
    configure(&mut keybindings);

    Config {
        keybindings,
        colors: ColorsConfig::default(),
        editor: EditorConfig::default(),
        commands: CommandAliases::default(),
    }
}

pub fn bind(mode: &mut HashMap<String, Vec<String>>, action: &str, bindings: &[&str]) {
    mode.insert(
        action.to_string(),
        bindings.iter().map(|binding| binding.to_string()).collect(),
    );
}

pub fn app_state() -> AppState {
    AppState::new(
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
    )
    .expect("test AppState should initialize")
}
