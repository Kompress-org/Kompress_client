//! Proves that `config.toml`'s `[editor] keybinding_mode` actually drives the
//! editing *paradigm* of canvas editors — not just the key→action mapping.
//!
//! Regression: the key pipeline honoured `keybinding_mode`, but every
//! `FormEditor` defaulted its internal paradigm to Vim, so Helix users got Vim
//! editing behaviour. The fix installs the configured preset on each editor.

use tui_pages::canvas::{BuiltinCanvasKeybindingPreset, FormEditor, TextAreaProvider};

/// Helix keeps a primary `Characterwise` selection alive in Normal mode; Vim
/// leaves the selection empty. This is the clearest paradigm-only divergence
/// and is applied immediately by `set_keybinding_preset`.
#[test]
fn config_keybinding_mode_drives_editor_paradigm() {
    let cfg = client::config::binds::config::Config::load_from_path(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("default_config.toml"),
    )
    .expect("load default_config.toml");
    let preset = cfg.editor.keybinding_mode.canvas_preset();

    // The committed default_config.toml selects helix.
    assert_eq!(preset, BuiltinCanvasKeybindingPreset::Helix);

    let mut editor = FormEditor::new(TextAreaProvider::from_text("hello world"));
    assert!(!editor.has_keybindings(), "fresh editor has no preset yet");

    editor.set_keybinding_preset(preset);

    let sel = format!("{:?}", editor.selection_state());
    assert!(
        sel.contains("Characterwise"),
        "expected a helix primary selection in Normal mode, got {sel}"
    );
}

/// Control: the Vim preset must NOT maintain a selection — confirms the
/// assertion above is paradigm-sensitive rather than always true.
#[test]
fn vim_preset_has_no_normal_mode_selection() {
    let mut editor = FormEditor::new(TextAreaProvider::from_text("hello world"));
    editor.set_keybinding_preset(BuiltinCanvasKeybindingPreset::Vim);
    assert_eq!(format!("{:?}", editor.selection_state()), "None");
}
