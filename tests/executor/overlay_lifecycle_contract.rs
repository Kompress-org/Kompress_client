//! Overlay input and command handler lifecycle contracts.

use crate::common::FocusManagerTestExt;
use client::bottom_panel::handler::CommandHandler;
use client::config::binds::config::{
    ColorsConfig, CommandAliases, Config, EditorConfig, ModeKeybindings,
};
use client::executor::overlay_input::{
    NavigationDirection, OverlayInputResult, OverlaySubmission, is_input_overlay, route_backspace,
    route_char, route_navigation, route_submit,
};
use client::focus_manager::{FocusManagerExt, FocusTarget};
use client::interaction::action::ResolvedAction;
use client::interaction::command_registry;
use client::modes::general::command_navigation::NavigationState;
use tui_pages::CommandResolver as TuiCommandResolver;

use crate::common::app_state;

type CommandResolver = TuiCommandResolver<ResolvedAction>;

fn command_resolver() -> CommandResolver {
    let config = Config {
        keybindings: ModeKeybindings::default(),
        colors: ColorsConfig::default(),
        i18n: Default::default(),
        editor: EditorConfig::default(),
        picker: Default::default(),
        key_menu: Default::default(),
        ledger: Default::default(),
        carry: Default::default(),
        commands: CommandAliases::default(),
        storage: Default::default(),
    };
    command_registry::build_resolver(&config, 1000)
}

#[test]
fn command_bar_open_clears_text_message_and_focuses_overlay() {
    let mut state = app_state();
    let mut orchestrator = crate::common::input_orchestrator();
    let mut resolver = command_resolver();
    state.interaction.command_input.push_char('x');
    state.interaction.command_message = "message".to_string();

    CommandHandler::open(&mut state, &mut orchestrator, &mut resolver);

    assert_eq!(state.interaction.command_input.text(), "");
    assert_eq!(state.interaction.command_message, "");
    assert!(matches!(
        orchestrator.current_target(),
        Some(FocusTarget::CommandBar)
    ));
}

#[test]
fn command_bar_close_clears_input_message_and_restores_page_focus() {
    let mut state = app_state();
    let mut orchestrator = crate::common::input_orchestrator();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();
    orchestrator.register_client_page(vec![FocusTarget::Button(0)]);
    CommandHandler::open(&mut state, &mut orchestrator, &mut resolver);
    state.interaction.command_input.push_char('w');
    state.interaction.command_message = "message".to_string();

    CommandHandler::close(
        orchestrator.current_target().as_ref(),
        &mut state,
        &mut orchestrator,
        &mut resolver,
        &mut navigation,
    );

    assert_eq!(state.interaction.command_input.text(), "");
    assert_eq!(state.interaction.command_message, "");
    assert!(matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Button(0))
    ));
}

#[test]
fn find_file_close_deactivates_navigation_state() {
    let mut state = app_state();
    let mut orchestrator = crate::common::input_orchestrator();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();
    navigation.activate_find_file(vec!["profile/table".to_string()]);
    orchestrator.open_client_overlay(FocusTarget::FindFilePalette);

    CommandHandler::close(
        orchestrator.current_target().as_ref(),
        &mut state,
        &mut orchestrator,
        &mut resolver,
        &mut navigation,
    );

    assert!(!navigation.active);
    assert!(navigation.filtered_options.is_empty());
    assert!(!matches!(
        orchestrator.current_target(),
        Some(FocusTarget::FindFilePalette)
    ));
}

#[test]
fn command_bar_route_char_backspace_and_submit_use_command_input() {
    let mut state = app_state();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();

    assert!(matches!(
        route_char(
            &FocusTarget::CommandBar,
            'w',
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert_eq!(state.interaction.command_input.text(), "w");

    assert!(matches!(
        route_backspace(
            &FocusTarget::CommandBar,
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert_eq!(state.interaction.command_input.text(), "");

    state.interaction.command_input.push_char('q');
    assert!(matches!(
        route_submit(&FocusTarget::CommandBar, &mut state, &mut navigation),
        OverlayInputResult::Submit(OverlaySubmission::Command(command)) if command == "q"
    ));
}

#[test]
fn find_file_route_char_navigation_backspace_and_submit_use_navigation_state() {
    let mut state = app_state();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();
    navigation.activate_find_file(vec![
        "profile/ledger_accounts".to_string(),
        "profile/invoices".to_string(),
    ]);

    assert!(matches!(
        route_char(
            &FocusTarget::FindFilePalette,
            'i',
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert_eq!(navigation.input().current_text(), "i");
    assert_eq!(state.interaction.command_message, "");

    assert!(matches!(
        route_navigation(
            &FocusTarget::FindFilePalette,
            NavigationDirection::Down,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert_eq!(
        navigation.get_selected_path().as_deref(),
        Some("profile/invoices")
    );

    assert!(matches!(
        route_submit(&FocusTarget::FindFilePalette, &mut state, &mut navigation),
        OverlayInputResult::Submit(OverlaySubmission::NavigateToPath(path)) if path == "profile/invoices"
    ));

    assert!(matches!(
        route_backspace(
            &FocusTarget::FindFilePalette,
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert_eq!(navigation.input().current_text(), "");
}

#[test]
fn search_palette_consumes_text_navigation_and_submit_closes() {
    let mut state = app_state();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();

    assert!(matches!(
        route_char(
            &FocusTarget::SearchPalette,
            's',
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert!(matches!(
        route_navigation(
            &FocusTarget::SearchPalette,
            NavigationDirection::Up,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert!(matches!(
        route_submit(&FocusTarget::SearchPalette, &mut state, &mut navigation),
        OverlayInputResult::Close
    ));
}

#[test]
fn non_input_overlays_are_not_handled_by_overlay_input_router() {
    let mut state = app_state();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();

    assert!(!is_input_overlay(&FocusTarget::Sidebar));
    assert!(matches!(
        route_char(
            &FocusTarget::Sidebar,
            'x',
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::NotHandled
    ));
}
