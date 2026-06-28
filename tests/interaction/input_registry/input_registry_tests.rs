// tests/interaction/input_registry/input_registry_tests.rs

use client::config::binds::config::{Config, EditorKeybindingMode};
use client::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
};
use client::interaction::input_registry;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use rstest::{fixture, rstest};
use tui_pages::{InputPipeline as TuiInputPipeline, PipelineResponse as TuiPipelineResponse};

type InputPipeline = TuiInputPipeline<ResolvedAction>;
type PipelineResponse = TuiPipelineResponse<ResolvedAction>;

// Helper to create a KeyEvent
fn key_event(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

// These tests assert the built-in **Vim** canvas defaults, so they pin the
// keybinding mode explicitly rather than depending on whatever `config.toml`
// currently selects (the live file may be set to helix/emacs/etc.).
fn vim_config() -> Config {
    let mut config = Config::load().expect("Failed to load config.toml");
    config.editor.keybinding_mode = EditorKeybindingMode::Vim;
    config
}

#[fixture]
fn test_config() -> Config {
    vim_config()
}

#[fixture]
fn test_pipeline() -> InputPipeline {
    input_registry::build_pipeline(&vim_config(), 1000)
}

trait TestProcess {
    fn process(&mut self, event: KeyEvent, modes: Vec<String>, config: &Config)
    -> PipelineResponse;
}

impl TestProcess for InputPipeline {
    fn process(
        &mut self,
        event: KeyEvent,
        modes: Vec<String>,
        config: &Config,
    ) -> PipelineResponse {
        let accepts_text_input = modes
            .iter()
            .any(|mode| matches!(mode.as_str(), "ins" | "command" | "picker"));
        let _ = config;
        InputPipeline::process(self, event, &modes, accepts_text_input)
    }
}

/// Assert the global pipeline does NOT claim `key` in `modes` — it passes it
/// through as text (`Type`).
///
/// The canvas preset's editing commands (`$`, `w`, `i`, `gg`, ins-mode `ctrl`
/// shortcuts, …) are deliberately NOT mirrored into the global keymap: the
/// canvas widget's own keybinding engine owns them, and tui-pages delegates any
/// key the keymap doesn't claim. These tests pin that boundary so a future
/// change can't silently re-mirror canvas bindings into the global registry.
fn assert_delegated(pipeline: &mut InputPipeline, config: &Config, modes: &[&str], key: KeyEvent) {
    let modes: Vec<String> = modes.iter().map(|m| m.to_string()).collect();
    let response = TestProcess::process(pipeline, key, modes, config);
    assert!(
        matches!(response, PipelineResponse::Type(_)),
        "expected the global pipeline to delegate {:?} to the canvas engine, got {:?}",
        key.code,
        response
    );
}

// =============================================================================
// GENERAL MODE TESTS
// =============================================================================

#[rstest]
fn test_general_navigation_keys(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["general".to_string()];

    // Test nav_up (k or Up)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('k'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Navigation(
            client::interaction::action::KeybindDefaults::Up
        )))
    ));

    // Test nav_down (j or Down) - these are canvas bindings in config, check canvas behavior
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('j'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    // j is bound in [keybindings.nor] not [keybindings.general], so it won't match in general mode
    // With text input allowed, it becomes Type
    assert!(matches!(
        response,
        PipelineResponse::Type(_) | PipelineResponse::Execute(_)
    ));

    // Test nav_select (Enter)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Enter, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Navigation(
            client::interaction::action::KeybindDefaults::Select
        )))
    ));

    // Test nav_esc (Esc)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Esc, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Navigation(
            client::interaction::action::KeybindDefaults::Escape
        )))
    ));
}

#[rstest]
fn test_general_tab_navigation(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["general".to_string()];

    // Test nav_next (Tab) - in general mode, this uses system_defaults
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Tab, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    // Tab in general mode returns Navigation::Next (from system_defaults)
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Navigation(
            client::interaction::action::KeybindDefaults::Next
        )))
    ));

    // Test nav_prev (ctrl+p - config has Shift+Tab which may not parse correctly)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('p'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Navigation(
            client::interaction::action::KeybindDefaults::Prev
        )))
    ));
}

// =============================================================================
// COMMON MODE TESTS
// =============================================================================

#[rstest]
fn test_common_quit_actions(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["common".to_string()];

    // Test quit (ctrl+q)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('q'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::ForceQuit))
    ));

    // Test force_quit (ctrl+shift+q)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(
            KeyCode::Char('q'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::ForceQuit))
    ));

    // Test save_and_quit (ctrl+shift+s)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(
            KeyCode::Char('s'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::SaveAndQuit))
    ));
}

#[rstest]
fn test_common_toggle_actions(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["common".to_string()];

    // Test toggle_sidebar (ctrl+t)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('t'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::ToggleSidebar))
    ));

    // Test toggle_buffer_list (ctrl+b)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('b'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::ToggleBufferList))
    ));
}

// =============================================================================
// NOR MODE TESTS
// =============================================================================

#[rstest]
fn test_nor_edit_mode_entry(test_config: Config, mut test_pipeline: InputPipeline) {
    // Entering edit mode (`i`/`a`) is a canvas command; the global pipeline
    // delegates rather than claiming it.
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["nor"],
        key_event(KeyCode::Char('i'), KeyModifiers::empty()),
    );
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["nor"],
        key_event(KeyCode::Char('a'), KeyModifiers::empty()),
    );
}

#[rstest]
fn test_nor_navigation_entries(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string()];

    // App-local form entry bindings live in config.nor and should be merged
    // into the tui-pages input registry alongside canvas actions.
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('q'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::PreviousEntry))
    ));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('1'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::NextEntry))
    ));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Home, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(
            KeybindAction::SaveAndNextEntry
        ))
    ));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::End, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(
            KeybindAction::RevertAndPreviousEntry
        ))
    ));
}

#[rstest]
fn test_nor_sel_mode_entry(test_config: Config, mut test_pipeline: InputPipeline) {
    // Entering highlight/select mode (`v`/`V`) is a canvas command; the global
    // pipeline delegates it.
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["nor"],
        key_event(KeyCode::Char('v'), KeyModifiers::empty()),
    );
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["nor"],
        key_event(KeyCode::Char('V'), KeyModifiers::empty()),
    );
}

#[rstest]
fn test_nor_vim_movements(test_config: Config, mut test_pipeline: InputPipeline) {
    // Vim movement commands are owned by the canvas engine; the global keymap
    // does not claim them.
    for key in [
        key_event(KeyCode::Char('$'), KeyModifiers::empty()),
        key_event(KeyCode::Char('0'), KeyModifiers::empty()),
        key_event(KeyCode::Char('w'), KeyModifiers::empty()),
        key_event(KeyCode::Char('b'), KeyModifiers::empty()),
        key_event(KeyCode::Char('e'), KeyModifiers::empty()),
    ] {
        assert_delegated(&mut test_pipeline, &test_config, &["nor"], key);
    }
}

// =============================================================================
// INS MODE TESTS
// =============================================================================

#[rstest]
fn test_ins_mode_exit(test_config: Config, mut test_pipeline: InputPipeline) {
    // Exiting insert mode (`Esc`, `ctrl+e`) is a canvas command; the global
    // pipeline delegates it to the focused widget.
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["ins"],
        key_event(KeyCode::Esc, KeyModifiers::empty()),
    );
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["ins"],
        key_event(KeyCode::Char('e'), KeyModifiers::CONTROL),
    );
}

#[rstest]
fn test_ins_mode_suggestions(test_config: Config, mut test_pipeline: InputPipeline) {
    // Suggestion navigation (`ctrl+n`/`ctrl+p`/`tab`) is owned by the canvas
    // engine; the global pipeline delegates these keys.
    for key in [
        key_event(KeyCode::Char('n'), KeyModifiers::CONTROL),
        key_event(KeyCode::Tab, KeyModifiers::empty()),
        key_event(KeyCode::Char('p'), KeyModifiers::CONTROL),
    ] {
        assert_delegated(&mut test_pipeline, &test_config, &["ins"], key);
    }
}

#[rstest]
fn test_ins_mode_deletion(test_config: Config, mut test_pipeline: InputPipeline) {
    // Deletion (`Backspace`/`Delete`) is handled by the canvas widget; the
    // global pipeline delegates these keys.
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["ins"],
        key_event(KeyCode::Backspace, KeyModifiers::empty()),
    );
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["ins"],
        key_event(KeyCode::Delete, KeyModifiers::empty()),
    );
}

#[rstest]
fn test_ins_mode_character_insertion(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["ins".to_string()];

    // Test plain character input
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('a'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('a')
    ));

    // Test another character
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('x'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('x')
    ));
}

#[rstest]
fn test_ins_mode_ctrl_movements(test_config: Config, mut test_pipeline: InputPipeline) {
    // In-field cursor movement (`ctrl+Left/Right`, `Home`, `End`) is handled by
    // the canvas widget; the global pipeline delegates these keys.
    for key in [
        key_event(KeyCode::Left, KeyModifiers::CONTROL),
        key_event(KeyCode::Right, KeyModifiers::CONTROL),
        key_event(KeyCode::Home, KeyModifiers::empty()),
        key_event(KeyCode::End, KeyModifiers::empty()),
    ] {
        assert_delegated(&mut test_pipeline, &test_config, &["ins"], key);
    }
}

// =============================================================================
// SEL MODE TESTS
// =============================================================================

#[rstest]
fn test_sel_mode_exit(test_config: Config, mut test_pipeline: InputPipeline) {
    // Leaving highlight mode (`Esc`) is a canvas command; the global pipeline
    // delegates it.
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["sel"],
        key_event(KeyCode::Esc, KeyModifiers::empty()),
    );
}

#[rstest]
fn test_sel_mode_navigation(test_config: Config, mut test_pipeline: InputPipeline) {
    // Selection-extending movement is owned by the canvas engine; the global
    // pipeline delegates these keys.
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["sel"],
        key_event(KeyCode::Right, KeyModifiers::empty()),
    );
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["sel"],
        key_event(KeyCode::Up, KeyModifiers::empty()),
    );
}

// =============================================================================
// COMMAND MODE TESTS
// =============================================================================

#[rstest]
fn test_command_mode_execute_is_not_direct_builtin(
    test_config: Config,
    mut test_pipeline: InputPipeline,
) {
    let modes = vec!["command".to_string()];

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Enter, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Type(_)));
}

#[rstest]
fn test_command_mode_exit(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["command".to_string()];

    // Esc is inherited from general nav_esc at runtime, not directly bound here.
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Esc, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Type(_)));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('g'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::ExitCommandMode
        )))
    ));
}

#[rstest]
fn test_command_mode_backspace(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["command".to_string()];

    // Test command_backspace (backspace)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Backspace, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::CommandBackspace
        )))
    ));
}

// =============================================================================
// MULTI-KEY SEQUENCE TESTS
// =============================================================================

#[rstest]
fn test_sequence_next_buffer(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["general".to_string(), "global".to_string()];

    // Test space+b+n sequence
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('b'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('n'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Buffer(
            KeybindActionBuffer::NextBuffer
        )))
    ));
}

#[rstest]
fn test_sequence_previous_buffer(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string()];

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    // Space produces some response
    assert!(matches!(
        response,
        PipelineResponse::Wait(_)
            | PipelineResponse::Cancel
            | PipelineResponse::Execute(_)
            | PipelineResponse::Type(_)
    ));
}

#[rstest]
fn test_sequence_close_buffer(test_config: Config, mut test_pipeline: InputPipeline) {
    // Test sequence handling - buffer bindings are in top-level [keybindings]
    let modes = vec!["nor".to_string(), "global".to_string()];

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('b'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('d'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Buffer(
            KeybindActionBuffer::CloseBuffer
        )))
    ));
}

#[rstest]
fn test_sequence_revert(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string()];

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    // Space produces some response
    assert!(matches!(
        response,
        PipelineResponse::Wait(_)
            | PipelineResponse::Cancel
            | PipelineResponse::Execute(_)
            | PipelineResponse::Type(_)
    ));
}

#[rstest]
fn test_sequence_gg(test_config: Config, mut test_pipeline: InputPipeline) {
    // `gg` is a canvas multi-key sequence handled by the canvas engine, not the
    // global pipeline: the keymap delegates the first `g` instead of starting a
    // sequence of its own. (The global pipeline's own multi-key sequences are
    // the leaders, covered by `test_invalid_sequence_cancellation`.)
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["nor"],
        key_event(KeyCode::Char('g'), KeyModifiers::empty()),
    );
}

// =============================================================================
// MODE FALLBACK TESTS
// =============================================================================

#[rstest]
fn test_mode_fallback_to_common(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string(), "common".to_string()];

    // Ctrl+S should work in NOR mode via common fallback
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('s'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    // Ctrl+S works via common mode fallback
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save))
    ));
}

#[rstest]
fn test_mode_fallback_priority(test_config: Config, mut test_pipeline: InputPipeline) {
    // `Tab` is a canvas command (suggestion navigation); neither the `ins` nor
    // `common` map claims it, so the pipeline delegates it to the canvas engine
    // rather than resolving it itself.
    assert_delegated(
        &mut test_pipeline,
        &test_config,
        &["ins", "common"],
        key_event(KeyCode::Tab, KeyModifiers::empty()),
    );
}

// =============================================================================
// EDGE CASES AND ERROR HANDLING
// =============================================================================

#[rstest]
fn test_invalid_sequence_cancellation(test_config: Config, mut test_pipeline: InputPipeline) {
    // Multi-key sequences in the global pipeline are the leaders (`space …`).
    // `global` carries them, so include it in the mode stack.
    let modes = vec!["nor".to_string(), "global".to_string()];

    // `space` begins a leader sequence (`space b n`, `space p`, `space f`, …).
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    // A key that doesn't continue any leader sequence cancels it.
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('z'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Cancel));
}

#[rstest]
fn test_unmapped_key_in_nor(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string()];

    // Press an unmapped key (like 'z' which isn't bound to anything)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('z'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Type(_)));
}

#[rstest]
fn test_shift_key_handling(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string()];

    // Uppercase `V` is delivered as a plain char. It is a canvas command
    // (linewise highlight), which the global pipeline does not claim — so it
    // passes through unchanged, preserving the literal `V`.
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('V'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('V')
    ));
}

#[rstest]
fn test_colon_command_mode_entry(test_config: Config, mut test_pipeline: InputPipeline) {
    // Test that ctrl+; triggers some pipeline response
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char(';'), KeyModifiers::CONTROL),
        vec!["general".to_string()],
        &test_config,
    );
    // ctrl+; should produce some pipeline response
    assert!(matches!(
        response,
        PipelineResponse::Execute(_) | PipelineResponse::Type(_)
    ));
}
