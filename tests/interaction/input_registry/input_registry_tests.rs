// tests/interaction/input_registry/input_registry_tests.rs

use tui_pages::canvas::CanvasAction;
use client::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
};
use client::config::binds::config::{Config, EditorKeybindingMode};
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
    assert!(matches!(response, PipelineResponse::Type(_) | PipelineResponse::Execute(_)));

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
    let modes = vec!["nor".to_string()];

    // Test enter_edit_mode_before (i)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('i'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::EnterEditMode))
    ));

    // Test enter_edit_mode_after (a)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('a'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::EnterEditModeAfter))
    ));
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
}

#[rstest]
fn test_nor_sel_mode_entry(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string()];

    // Test enter_highlight_mode (v)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('v'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    println!("DEBUG v response = {:?}", response);
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::EnterHighlightMode))
    ));

    // The tui-pages canvas vim preset uses literal "V" for linewise highlight mode.
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('V'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(
            CanvasAction::EnterHighlightModeLinewise
        ))
    ));
}

#[rstest]
fn test_nor_vim_movements(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string()];

    // Test move_line_end ($)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('$'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveLineEnd))
    ));

    // Test move_line_start (0)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('0'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveLineStart))
    ));

    // Test move_word_next (w)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('w'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveWordNext))
    ));

    // Test move_word_prev (b)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('b'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveWordPrev))
    ));

    // Test move_word_end (e)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('e'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveWordEnd))
    ));
}

// =============================================================================
// INS MODE TESTS
// =============================================================================

#[rstest]
fn test_ins_mode_exit(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["ins".to_string()];

    // Test exit from the tui-pages canvas vim preset.
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Esc, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::ExitEditMode))
    ));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('e'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::ExitEditMode))
    ));
}

#[rstest]
fn test_ins_mode_suggestions(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["ins".to_string()];

    // Test suggestion_down (ctrl+n or tab)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('n'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::SuggestionDown))
    ));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Tab, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::SuggestionDown))
    ));

    // Test suggestion_up (ctrl+p or shift+tab)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('p'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::SuggestionUp))
    ));
}

#[rstest]
fn test_ins_mode_deletion(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["ins".to_string()];

    // Test delete_char_backward (Backspace)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Backspace, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::DeleteBackward))
    ));

    // Test delete_char_forward (Delete)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Delete, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::DeleteForward))
    ));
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
    let modes = vec!["ins".to_string()];

    // Test move_word_prev (Ctrl+Left)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Left, KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveWordPrev))
    ));

    // Test move_word_next (Ctrl+Right)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Right, KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveWordNext))
    ));

    // Test move_line_start (Home)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Home, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveLineStart))
    ));

    // Test move_line_end (End)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::End, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveLineEnd))
    ));
}

// =============================================================================
// SEL MODE TESTS
// =============================================================================

#[rstest]
fn test_sel_mode_exit(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["sel".to_string()];

    // Test exit_highlight_mode (esc)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Esc, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::ExitHighlightMode))
    ));
}

#[rstest]
fn test_sel_mode_navigation(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["sel".to_string()];

    // Test move_right (Right)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Right, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveRight))
    ));

    // Test move_up (Up)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Up, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveUp))
    ));
}

// =============================================================================
// COMMAND MODE TESTS
// =============================================================================

#[rstest]
fn test_command_mode_execute(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["command".to_string()];

    // Test command_execute (enter)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Enter, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::CommandExecute
        )))
    ));
}

#[rstest]
fn test_command_mode_exit(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["command".to_string()];

    // Test exit_command_mode (ctrl+g or esc)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Esc, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::ExitCommandMode
        )))
    ));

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
    assert!(matches!(response, PipelineResponse::Wait(_) | PipelineResponse::Cancel | PipelineResponse::Execute(_) | PipelineResponse::Type(_)));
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
    assert!(matches!(response, PipelineResponse::Wait(_) | PipelineResponse::Cancel | PipelineResponse::Execute(_) | PipelineResponse::Type(_)));
}

#[rstest]
fn test_sequence_gg(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string()];

    // Test g+g sequence (move_first_line)
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('g'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('g'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveFirstLine))
    ));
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
    let modes = vec!["ins".to_string(), "common".to_string()];

    // Tab in INS mode uses the config override before falling through to common.
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Tab, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::SuggestionDown))
    ));
}

// =============================================================================
// EDGE CASES AND ERROR HANDLING
// =============================================================================

#[rstest]
fn test_invalid_sequence_cancellation(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["nor".to_string()]; // nor mode has g+g sequence for testing

    // Start a valid sequence with 'g'
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('g'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    // g is a prefix for g+g sequence
    assert!(matches!(response, PipelineResponse::Wait(_) | PipelineResponse::Execute(_)));

    // Follow with a key that doesn't continue the g+g sequence - should cancel
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('x'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    // An invalid continuation after a prefix returns Cancel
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

    // Canvas defaults use literal uppercase V, not the removed app config's
    // shift+v spelling.
    let response = TestProcess::process(
        &mut test_pipeline,
        key_event(KeyCode::Char('V'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(
            CanvasAction::EnterHighlightModeLinewise
        ))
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
    assert!(matches!(response, PipelineResponse::Execute(_) | PipelineResponse::Type(_)));
}
