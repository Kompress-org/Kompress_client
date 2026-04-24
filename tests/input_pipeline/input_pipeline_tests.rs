// tests/input_pipeline/input_pipeline_tests.rs

use canvas::CanvasAction;
use client::action_engine::canvas_action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
};
use client::config::binds::config::Config;
use client::input_pipeline::pipeline::InputPipeline;
use client::input_pipeline::response::PipelineResponse;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use rstest::{fixture, rstest};

// Helper to create a KeyEvent
fn key_event(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

#[fixture]
fn test_config() -> Config {
    Config::load().expect("Failed to load config.toml")
}

#[fixture]
fn test_pipeline() -> InputPipeline {
    InputPipeline::new(1000) // 1 second timeout
}

// =============================================================================
// GENERAL MODE TESTS
// =============================================================================

#[rstest]
fn test_general_navigation_keys(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["general".to_string()];

    // Test nav_up (k or Up)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('k'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveUp))
    ));

    // Test nav_down (j or Down)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('j'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveDown))
    ));

    // Test nav_select (Enter)
    let response = test_pipeline.process(
        key_event(KeyCode::Enter, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::NextField))
    ));

    // Test nav_esc (Esc)
    let response = test_pipeline.process(
        key_event(KeyCode::Esc, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::ExitEditMode))
    ));
}

#[rstest]
fn test_general_tab_navigation(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["general".to_string()];

    // Test nav_next (Tab)
    let response = test_pipeline.process(
        key_event(KeyCode::Tab, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::NextField))
    ));

    // Test nav_prev (Shift+Tab)
    let response = test_pipeline.process(
        key_event(KeyCode::BackTab, KeyModifiers::SHIFT),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::PrevField))
    ));
}

#[rstest]
fn test_general_open_search(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["general".to_string()];

    // Test open_search (ctrl+f)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('f'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::OpenSearch))
    ));
}

// =============================================================================
// COMMON MODE TESTS
// =============================================================================

#[rstest]
fn test_common_save_action(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["common".to_string()];

    // Test save (ctrl+s)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('s'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save))
    ));
}

#[rstest]
fn test_common_quit_actions(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["common".to_string()];

    // Test quit (ctrl+q)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('q'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::ForceQuit))
    ));

    // Test force_quit (ctrl+shift+q)
    let response = test_pipeline.process(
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
    let response = test_pipeline.process(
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
    let response = test_pipeline.process(
        key_event(KeyCode::Char('t'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::ToggleSidebar))
    ));

    // Test toggle_buffer_list (ctrl+b)
    let response = test_pipeline.process(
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
// READ-ONLY MODE TESTS
// =============================================================================

#[rstest]
fn test_readonly_edit_mode_entry(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["read_only".to_string()];

    // Test enter_edit_mode_before (i)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('i'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::EnterEditMode))
    ));

    // Test enter_edit_mode_after (a)
    let response = test_pipeline.process(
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
fn test_readonly_navigation_entries(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["read_only".to_string()];

    // Test previous_entry (left or q)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('q'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveLeft))
    ));

    // Test next_entry (right or 1)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('1'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveRight))
    ));
}

#[rstest]
fn test_readonly_highlight_mode_entry(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["read_only".to_string()];

    // Test enter_highlight_mode (v)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('v'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::EnterHighlightMode))
    ));

    // Test enter_highlight_mode_linewise (shift+v / V)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('V'), KeyModifiers::SHIFT),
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
fn test_readonly_vim_movements(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["read_only".to_string()];

    // Test move_line_end ($)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('$'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveLineEnd))
    ));

    // Test move_line_start (0)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('0'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveLineStart))
    ));

    // Test move_word_next (w)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('w'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveWordNext))
    ));

    // Test move_word_prev (b)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('b'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveWordPrev))
    ));

    // Test move_word_end (e)
    let response = test_pipeline.process(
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
// EDIT MODE TESTS
// =============================================================================

#[rstest]
fn test_edit_mode_exit(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["edit".to_string()];

    // Test exit (esc or ctrl+e)
    let response = test_pipeline.process(
        key_event(KeyCode::Esc, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::ExitEditMode))
    ));

    let response = test_pipeline.process(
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
fn test_edit_mode_suggestions(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["edit".to_string()];

    // Test suggestion_down (ctrl+n or tab)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('n'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::SuggestionDown))
    ));

    // Test suggestion_up (ctrl+p or shift+tab)
    let response = test_pipeline.process(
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
fn test_edit_mode_deletion(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["edit".to_string()];

    // Test delete_char_backward (Backspace)
    let response = test_pipeline.process(
        key_event(KeyCode::Backspace, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::DeleteBackward))
    ));

    // Test delete_char_forward (Delete)
    let response = test_pipeline.process(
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
fn test_edit_mode_character_insertion(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["edit".to_string()];

    // Test plain character input - should be converted to InsertChar
    let response = test_pipeline.process(
        key_event(KeyCode::Char('a'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::InsertChar('a')))
    ));

    // Test another character
    let response = test_pipeline.process(
        key_event(KeyCode::Char('x'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::InsertChar('x')))
    ));
}

#[rstest]
fn test_edit_mode_ctrl_movements(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["edit".to_string()];

    // Test move_word_prev (Ctrl+Left)
    let response = test_pipeline.process(
        key_event(KeyCode::Left, KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveWordPrev))
    ));

    // Test move_word_next (Ctrl+Right)
    let response = test_pipeline.process(
        key_event(KeyCode::Right, KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveWordNext))
    ));

    // Test move_first_line (Ctrl+Home)
    let response = test_pipeline.process(
        key_event(KeyCode::Home, KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveFirstLine))
    ));

    // Test move_last_line (Ctrl+End)
    let response = test_pipeline.process(
        key_event(KeyCode::End, KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveLastLine))
    ));
}

// =============================================================================
// HIGHLIGHT MODE TESTS
// =============================================================================

#[rstest]
fn test_highlight_mode_exit(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["highlight".to_string()];

    // Test exit_highlight_mode (esc)
    let response = test_pipeline.process(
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
fn test_highlight_mode_navigation(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["highlight".to_string()];

    // Test move_right (Right)
    let response = test_pipeline.process(
        key_event(KeyCode::Right, KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Canvas(CanvasAction::MoveRight))
    ));

    // Test move_up (Up)
    let response = test_pipeline.process(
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
    let response = test_pipeline.process(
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
    let response = test_pipeline.process(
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

    let response = test_pipeline.process(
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
    let response = test_pipeline.process(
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
    let response = test_pipeline.process(
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = test_pipeline.process(
        key_event(KeyCode::Char('b'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = test_pipeline.process(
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
    let modes = vec!["general".to_string()];

    // Test space+b+p sequence
    let response = test_pipeline.process(
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = test_pipeline.process(
        key_event(KeyCode::Char('b'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = test_pipeline.process(
        key_event(KeyCode::Char('p'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Buffer(
            KeybindActionBuffer::PreviousBuffer
        )))
    ));
}

#[rstest]
fn test_sequence_close_buffer(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["general".to_string()];

    // Test space+b+d sequence
    let response = test_pipeline.process(
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = test_pipeline.process(
        key_event(KeyCode::Char('b'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = test_pipeline.process(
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
    let modes = vec!["general".to_string()];

    // Test space+b+r sequence
    let response = test_pipeline.process(
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = test_pipeline.process(
        key_event(KeyCode::Char('b'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = test_pipeline.process(
        key_event(KeyCode::Char('r'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Revert))
    ));
}

#[rstest]
fn test_sequence_gg(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["read_only".to_string()];

    // Test g+g sequence (move_first_line)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('g'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    let response = test_pipeline.process(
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
    let modes = vec!["read_only".to_string(), "common".to_string()];

    // Ctrl+S should work in read_only mode via common fallback
    let response = test_pipeline.process(
        key_event(KeyCode::Char('s'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Save))
    ));
}

#[rstest]
fn test_mode_fallback_priority(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["edit".to_string(), "common".to_string()];

    // Tab in edit mode should trigger suggestion_down, not common nav_next
    let response = test_pipeline.process(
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
    let modes = vec!["general".to_string()];

    // Start a valid sequence
    let response = test_pipeline.process(
        key_event(KeyCode::Char(' '), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Wait(_)));

    // Follow with an invalid key
    let response = test_pipeline.process(
        key_event(KeyCode::Char('x'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Cancel));
}

#[rstest]
fn test_unmapped_key_in_readonly(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["read_only".to_string()];

    // Press an unmapped key (like 'z' which isn't bound to anything)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('z'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(response, PipelineResponse::Type(_)));
}

#[rstest]
fn test_shift_key_handling(test_config: Config, mut test_pipeline: InputPipeline) {
    let modes = vec!["read_only".to_string()];

    // Send lowercase 'v' WITH Shift modifier (this is what config expects)
    let response = test_pipeline.process(
        key_event(KeyCode::Char('v'), KeyModifiers::SHIFT),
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
    let modes = vec!["general".to_string()];

    // Test : to enter command mode (if bound)
    let response = test_pipeline.process(
        key_event(KeyCode::Char(':'), KeyModifiers::empty()),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::EnterCommandMode
        )))
    ));

    // Test ctrl+; as alternative
    let response = test_pipeline.process(
        key_event(KeyCode::Char(';'), KeyModifiers::CONTROL),
        modes.clone(),
        &test_config,
    );
    assert!(matches!(
        response,
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::EnterCommandMode
        )))
    ));
}
