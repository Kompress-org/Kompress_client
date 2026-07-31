// tests/interaction/input_registry/pipeline_contract.rs
//!
//! Contract tests for InputPipeline behavior.
//!
//! These tests freeze the mode/text and sequence behavior provided by tui-pages.

use tui_pages::canvas::CanvasAction;
use client::interaction::action::{KeybindAction, ResolvedAction};
use client::config::binds::config::Config;
use client::interaction::input_registry;
use crate::common::{bind, char_key, config_with_bindings, key_event, shift_key};
use crossterm::event::{KeyCode, KeyModifiers};
use tui_pages::{InputPipeline as TuiInputPipeline, PipelineResponse as TuiPipelineResponse};

type InputPipeline = TuiInputPipeline<ResolvedAction>;
type PipelineResponse = TuiPipelineResponse<ResolvedAction>;

fn empty_config() -> Config {
    config_with_bindings(|_| {})
}

fn pipeline_response(
    pipeline: &mut InputPipeline,
    event: crossterm::event::KeyEvent,
    modes: &[&str],
    accepts_text_input: bool,
    config: &Config,
) -> PipelineResponse {
    let _ = config;
    pipeline.process(event, modes, accepts_text_input)
}

fn assert_execute(response: PipelineResponse, expected: ResolvedAction) {
    match response {
        PipelineResponse::Execute(actual) => assert_eq!(actual, expected),
        other => panic!("expected Execute({expected:?}), got {other:?}"),
    }
}

fn assert_cancel(response: PipelineResponse) {
    match response {
        PipelineResponse::Cancel => {}
        other => panic!("expected Cancel, got {other:?}"),
    }
}

#[test]
fn plain_char_in_insert_mode_returns_type_passthrough() {
    let config = empty_config();
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(&mut pipeline, char_key('a'), &["ins"], true, &config);

    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('a')
    ));
}

#[test]
fn printable_chars_in_insert_mode_return_type_passthrough() {
    let config = empty_config();

    for c in ['x', 'X', '0', '9', ' ', '-', '_'] {
        let mut pipeline = input_registry::build_pipeline(&config, 1000);
        let response = pipeline_response(&mut pipeline, char_key(c), &["ins"], true, &config);

        assert!(matches!(
            response,
            PipelineResponse::Type(chord) if chord.code == KeyCode::Char(actual) && actual == c
        ));
    }
}

#[test]
fn shift_char_in_insert_mode_returns_type_passthrough() {
    let config = empty_config();
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(&mut pipeline, shift_key('A'), &["ins"], true, &config);

    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('a')
    ));
}

#[test]
fn plain_char_in_command_mode_returns_type_passthrough() {
    let config = empty_config();
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(&mut pipeline, char_key('a'), &["command"], true, &config);

    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('a')
    ));
}

#[test]
fn plain_char_in_picker_mode_returns_type_passthrough() {
    let config = empty_config();
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(&mut pipeline, char_key('b'), &["picker"], true, &config);

    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('b')
    ));
}

#[test]
fn plain_char_ignores_general_binding_when_text_input_is_accepted() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.general, "save", &["j"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(
        &mut pipeline,
        char_key('j'),
        &["ins", "general"],
        true,
        &config,
    );

    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('j')
    ));
}

#[test]
fn same_plain_char_uses_general_binding_when_text_input_is_not_accepted() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.general, "save", &["j"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(
        &mut pipeline,
        char_key('j'),
        &["ins", "general"],
        false,
        &config,
    );

    assert_execute(
        response,
        ResolvedAction::Keybind(KeybindAction::Save),
    );
}

#[test]
fn non_text_keybinding_resolves_while_text_input_is_accepted() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.ins, "exit_edit_mode", &["esc"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(
        &mut pipeline,
        key_event(KeyCode::Esc, KeyModifiers::empty()),
        &["ins"],
        true,
        &config,
    );

    assert_execute(
        response,
        ResolvedAction::Canvas(CanvasAction::ExitEditMode),
    );
}

#[test]
fn first_mode_binding_wins_for_same_key() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.nor, "next_field", &["tab"]);
        bind(&mut keybindings.ins, "move_next", &["tab"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(
        &mut pipeline,
        key_event(KeyCode::Tab, KeyModifiers::empty()),
        &["nor", "ins"],
        false,
        &config,
    );

    assert_execute(
        response,
        ResolvedAction::Canvas(CanvasAction::NextField),
    );
}

#[test]
fn insert_mode_tab_can_resolve_insert_specific_binding() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.ins, "move_next", &["tab"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(
        &mut pipeline,
        key_event(KeyCode::Tab, KeyModifiers::empty()),
        &["ins"],
        true,
        &config,
    );

    assert_execute(
        response,
        ResolvedAction::Canvas(CanvasAction::Intent(tui_pages::InteractionIntent::Move(
            tui_pages::InteractionMovement::Next,
        ))),
    );
}

#[test]
fn multi_key_prefix_returns_wait_with_hints() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.nor, "save", &["g g"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(&mut pipeline, char_key('g'), &["nor"], false, &config);

    match response {
        PipelineResponse::Wait(hints) => {
            assert_eq!(hints.len(), 1);
            assert_eq!(hints[0].key.code, KeyCode::Char('g'));
            assert_eq!(hints[0].action, ResolvedAction::Keybind(KeybindAction::Save));
        }
        other => panic!("expected Wait for multi-key prefix, got {other:?}"),
    }
}

#[test]
fn completed_multi_key_sequence_returns_execute() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.nor, "save", &["g g"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let first = pipeline_response(&mut pipeline, char_key('g'), &["nor"], false, &config);
    let second = pipeline_response(&mut pipeline, char_key('g'), &["nor"], false, &config);

    assert!(matches!(first, PipelineResponse::Wait(_)));
    assert_execute(
        second,
        ResolvedAction::Keybind(KeybindAction::Save),
    );
}

#[test]
fn invalid_multi_key_continuation_returns_cancel() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.nor, "save", &["g g"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let first = pipeline_response(&mut pipeline, char_key('g'), &["nor"], false, &config);
    let second = pipeline_response(&mut pipeline, char_key('x'), &["nor"], false, &config);

    assert!(matches!(first, PipelineResponse::Wait(_)));
    assert_cancel(second);
}

#[test]
fn multi_key_sequence_resets_after_completion() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.nor, "save", &["g g"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let _ = pipeline_response(&mut pipeline, char_key('g'), &["nor"], false, &config);
    let completed = pipeline_response(&mut pipeline, char_key('g'), &["nor"], false, &config);
    let fresh = pipeline_response(&mut pipeline, char_key('g'), &["nor"], false, &config);

    assert_execute(
        completed,
        ResolvedAction::Keybind(KeybindAction::Save),
    );
    assert!(matches!(fresh, PipelineResponse::Wait(_)));
}

#[test]
fn common_mode_in_stack_provides_fallback() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.common, "save", &["ctrl+s"]);
    });
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(
        &mut pipeline,
        key_event(KeyCode::Char('s'), KeyModifiers::CONTROL),
        &["nor", "common"],
        false,
        &config,
    );

    assert_execute(
        response,
        ResolvedAction::Keybind(KeybindAction::Save),
    );
}

#[test]
fn empty_mode_list_falls_back_to_type() {
    let config = empty_config();
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(&mut pipeline, char_key('a'), &[], true, &config);

    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('a')
    ));
}

#[test]
fn unknown_mode_falls_back_to_type() {
    let config = empty_config();
    let mut pipeline = input_registry::build_pipeline(&config, 1000);

    let response = pipeline_response(&mut pipeline, char_key('j'), &["unknown_mode"], true, &config);

    assert!(matches!(
        response,
        PipelineResponse::Type(chord) if chord.code == KeyCode::Char('j')
    ));
}
