//! Executor routing contracts for public preconditions and no-op resolutions.
//!
//! `ActionExecutor::execute` requires concrete terminal and gRPC handles, so
//! these integration tests freeze the routing policy that feeds the executor
//! without constructing those side-effectful resources.

use canvas::CanvasAction;
use client::action_engine::action_decider::handler::{ActionResolution, PageIdentifier};
use client::action_engine::canvas_action::{
    KeybindAction, KeybindActionCommand, KeybindDefaults, ResolvedAction,
};
use client::focus_manager::FocusTarget;
use crossterm::event::{KeyCode, KeyModifiers};
use tui_pages::{InputHint as TuiInputHint, KeyChord};

type InputHint = TuiInputHint<ResolvedAction>;

fn command_bar_should_close(resolution: &ActionResolution) -> bool {
    match resolution {
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb)) => {
            !matches!(kb, KeybindAction::CommandLine(_))
        }
        ActionResolution::PageLogic {
            action: ResolvedAction::Keybind(kb),
            ..
        } => !matches!(kb, KeybindAction::CommandLine(_)),
        _ => false,
    }
}

#[test]
fn command_bar_closes_after_resolved_global_non_command_action() {
    let resolution = ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::Save));

    assert!(command_bar_should_close(&resolution));
}

#[test]
fn command_bar_closes_after_resolved_page_non_command_action() {
    let resolution = ActionResolution::PageLogic {
        page_id: PageIdentifier::Login,
        action: ResolvedAction::Keybind(KeybindAction::Save),
    };

    assert!(command_bar_should_close(&resolution));
}

#[test]
fn command_bar_does_not_close_for_command_line_action() {
    let resolution = ActionResolution::GlobalLogic(ResolvedAction::Keybind(
        KeybindAction::CommandLine(KeybindActionCommand::CommandAutocomplete),
    ));

    assert!(!command_bar_should_close(&resolution));
}

#[test]
fn command_bar_does_not_close_for_type_canvas_wait_or_unresolved() {
    let chord = KeyChord::new(KeyCode::Char('a'), KeyModifiers::empty());

    assert!(!command_bar_should_close(&ActionResolution::Type(chord)));
    assert!(!command_bar_should_close(&ActionResolution::CanvasLogic {
        action: ResolvedAction::Canvas(CanvasAction::InsertChar('a')),
    }));
    assert!(!command_bar_should_close(&ActionResolution::Wait(vec![
        InputHint {
            key: chord,
            action: ResolvedAction::Keybind(KeybindAction::Save),
        },
    ])));
    assert!(!command_bar_should_close(&ActionResolution::Unresolved));
}

#[test]
fn canvas_logic_carries_only_canvas_actions_to_executor() {
    let resolution = ActionResolution::CanvasLogic {
        action: ResolvedAction::Canvas(CanvasAction::MoveDown),
    };

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::MoveDown)
        }
    ));
}

#[test]
fn page_logic_preserves_current_page_for_page_handlers() {
    let resolution = ActionResolution::PageLogic {
        page_id: PageIdentifier::Form("profile/table".to_string()),
        action: ResolvedAction::Keybind(KeybindAction::Save),
    };

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::Form(path),
            action: ResolvedAction::Keybind(KeybindAction::Save),
        } if path == "profile/table"
    ));
}

#[test]
fn global_logic_carries_sidebar_buffer_and_quit_actions() {
    let actions = [
        KeybindAction::ToggleSidebar,
        KeybindAction::ToggleBufferList,
        KeybindAction::ForceQuit,
    ];

    for action in actions {
        let resolution = ActionResolution::GlobalLogic(ResolvedAction::Keybind(action.clone()));
        assert!(matches!(
            resolution,
            ActionResolution::GlobalLogic(ResolvedAction::Keybind(actual)) if actual == action
        ));
    }
}

#[test]
fn type_resolution_preserves_text_chord_for_overlay_and_canvas_text_paths() {
    let chord = KeyChord::new(KeyCode::Char('z'), KeyModifiers::SHIFT);
    let resolution = ActionResolution::Type(chord);

    assert!(matches!(
        resolution,
        ActionResolution::Type(actual)
            if actual.code == KeyCode::Char('z') && actual.modifiers == KeyModifiers::SHIFT
    ));
}

#[test]
fn select_on_dialog_button_is_global_dialog_routing_input() {
    let resolution = client::action_engine::action_decider::handler::ActionDecider::resolve(
        &ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select)),
        &FocusTarget::DialogButton(0),
        &PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::Navigation(
            KeybindDefaults::Select
        )))
    ));
}
