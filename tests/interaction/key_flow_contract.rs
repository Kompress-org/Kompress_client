//! End-to-end key flow contracts from KeyEvent through InputOrchestrator.

use crate::common::FocusManagerTestExt;
use client::config::binds::config::Config;
use client::focus_manager::{FocusManagerExt, FocusTarget};
use client::interaction::action::{
    KeybindAction, KeybindActionCommand, KeybindDefaults, ResolvedAction,
};
use client::interaction::command_registry;
use client::interaction::input_registry;
use client::interaction::orchestrator::logic::InputOrchestrator;
use client::interaction::routing::handler::{ActionDecider, ActionResolution};
use client::navigation::{Page, Router};
use client::state::app::state::AppState;
use crossterm::event::{KeyCode, KeyModifiers};
use tui_pages::canvas::{AppMode, CanvasAction};
use tui_pages::{CommandResponse, PipelineResponse};

use crate::common::{app_state, bind, char_key, config_with_bindings, key_event};

fn empty_config() -> Config {
    config_with_bindings(|_| {})
}

fn resolve_key(
    orchestrator: &mut InputOrchestrator,
    router: &Router,
    state: &AppState,
    config: &Config,
    key: crossterm::event::KeyEvent,
) -> ActionResolution {
    let mut input = input_registry::build_pipeline(config, 1000);
    let command = command_registry::build_resolver(config, 1000);
    let context = orchestrator.assemble(state, router);
    let response = input.process(key, &context.mode_stack, context.accepts_text_input);
    let response = if context.accepts_text_input
        && matches!(
            orchestrator.focus_manager.current_target(),
            Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_))
        ) {
        match response {
            PipelineResponse::Type(chord) => tui_pages::canvas::text_chord_to_action(chord)
                .map(PipelineResponse::Execute)
                .unwrap_or(PipelineResponse::Type(chord)),
            response => response,
        }
    } else {
        response
    };
    let response = match response {
        PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::CommandExecute,
        ))) if matches!(
            orchestrator.focus_manager.current_target(),
            Some(FocusTarget::CommandBar)
        ) =>
        {
            match command.process(state.interaction.command_input.text().trim()) {
                CommandResponse::Execute(action) => PipelineResponse::Execute(action),
                CommandResponse::Incomplete(_) => {
                    PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                        KeybindActionCommand::CommandIncomplete,
                    )))
                }
                CommandResponse::Unknown => PipelineResponse::Execute(ResolvedAction::Keybind(
                    KeybindAction::CommandLine(KeybindActionCommand::CommandUnknown),
                )),
                CommandResponse::Empty => PipelineResponse::Execute(ResolvedAction::Keybind(
                    KeybindAction::CommandLine(KeybindActionCommand::ExitCommandMode),
                )),
            }
        }
        response => response,
    };

    match response {
        PipelineResponse::Execute(action) => {
            let focus = orchestrator
                .focus_manager
                .current_target()
                .unwrap_or(FocusTarget::Button(0));
            ActionDecider::resolve(&action, &focus, &context.focus)
        }
        PipelineResponse::Type(chord) => ActionResolution::Type(chord),
        PipelineResponse::Wait(hints) => ActionResolution::Wait(hints),
        PipelineResponse::Cancel => ActionResolution::Unresolved,
    }
}

#[test]
fn tab_on_button_routes_to_focus_navigation() {
    let config = empty_config();
    let state = app_state();
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0), FocusTarget::Button(1)]);

    let resolution = resolve_key(
        &mut orchestrator,
        &router,
        &state,
        &config,
        key_event(KeyCode::Tab, KeyModifiers::empty()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::Navigation(
            KeybindDefaults::Next
        )))
    ));
}

#[test]
fn j_on_canvas_in_normal_mode_routes_to_canvas_movement() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.nor, "move_down", &["j"]);
    });
    let state = app_state();
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::CanvasField(0), FocusTarget::Button(0)]);

    let resolution = resolve_key(&mut orchestrator, &router, &state, &config, char_key('j'));

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::MoveDown)
        }
    ));
}

#[test]
fn k_on_canvas_in_normal_mode_routes_to_canvas_movement() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.nor, "move_up", &["k"]);
    });
    let state = app_state();
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::CanvasField(0), FocusTarget::Button(0)]);

    let resolution = resolve_key(&mut orchestrator, &router, &state, &config, char_key('k'));

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::MoveUp)
        }
    ));
}

#[test]
fn plain_char_on_canvas_in_insert_mode_becomes_insert_char() {
    let config = empty_config();
    let state = app_state();
    let mut router = Router::new();
    router.go_to_login();
    if let Page::Login(page) = &mut router.current {
        page.editor.set_mode(AppMode::Ins);
    }
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::CanvasField(0), FocusTarget::Button(0)]);

    let resolution = resolve_key(&mut orchestrator, &router, &state, &config, char_key('x'));

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::InsertChar('x'))
        }
    ));
}

#[test]
fn shifted_char_on_canvas_in_insert_mode_preserves_original_case() {
    let config = empty_config();
    let state = app_state();
    let mut router = Router::new();
    router.go_to_login();
    if let Page::Login(page) = &mut router.current {
        page.editor.set_mode(AppMode::Ins);
    }
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::CanvasField(0), FocusTarget::Button(0)]);

    let resolution = resolve_key(
        &mut orchestrator,
        &router,
        &state,
        &config,
        key_event(KeyCode::Char('X'), KeyModifiers::SHIFT),
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::InsertChar('X'))
        }
    ));
}

#[test]
fn plain_char_in_command_bar_becomes_type() {
    let config = empty_config();
    let state = app_state();
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .open_client_overlay(FocusTarget::CommandBar);

    let resolution = resolve_key(&mut orchestrator, &router, &state, &config, char_key('w'));

    assert!(matches!(
        resolution,
        ActionResolution::Type(chord) if chord.code == KeyCode::Char('w')
    ));
}

#[test]
fn enter_in_command_bar_resolves_command() {
    let config = empty_config();
    let mut state = app_state();
    state.interaction.command_input.push_char('w');
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .open_client_overlay(FocusTarget::CommandBar);

    let resolution = resolve_key(
        &mut orchestrator,
        &router,
        &state,
        &config,
        key_event(KeyCode::Enter, KeyModifiers::empty()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            action: ResolvedAction::Keybind(KeybindAction::Save),
            ..
        }
    ));
}

#[test]
fn esc_in_command_bar_exits_command_mode() {
    let config = empty_config();
    let state = app_state();
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .open_client_overlay(FocusTarget::CommandBar);

    let resolution = resolve_key(
        &mut orchestrator,
        &router,
        &state,
        &config,
        key_event(KeyCode::Esc, KeyModifiers::empty()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::ExitCommandMode
        )))
    ));
}

#[test]
fn colon_opens_command_bar() {
    let config = config_with_bindings(|keybindings| {
        bind(&mut keybindings.general, "enter_command_mode", &[":"]);
    });
    let state = app_state();
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0)]);

    let resolution = resolve_key(&mut orchestrator, &router, &state, &config, char_key(':'));

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::EnterCommandMode
        )))
    ));
}

#[test]
fn picker_typing_remains_type() {
    let config = empty_config();
    let state = app_state();
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .set_client_focus(FocusTarget::Picker);

    let resolution = resolve_key(&mut orchestrator, &router, &state, &config, char_key('a'));

    assert!(matches!(
        resolution,
        ActionResolution::Type(chord) if chord.code == KeyCode::Char('a')
    ));
}

#[test]
fn tab_in_picker_routes_to_autocomplete() {
    let config = empty_config();
    let state = app_state();
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .set_client_focus(FocusTarget::Picker);

    let resolution = resolve_key(
        &mut orchestrator,
        &router,
        &state,
        &config,
        key_event(KeyCode::Tab, KeyModifiers::empty()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::CommandAutocomplete
        )))
    ));
}

#[test]
fn search_palette_typing_remains_type() {
    let config = empty_config();
    let state = app_state();
    let router = Router::new();
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .set_client_focus(FocusTarget::SearchPalette);

    let resolution = resolve_key(&mut orchestrator, &router, &state, &config, char_key('s'));

    assert!(matches!(
        resolution,
        ActionResolution::Type(chord) if chord.code == KeyCode::Char('s')
    ));
}
