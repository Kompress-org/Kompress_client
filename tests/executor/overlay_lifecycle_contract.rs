//! Overlay input and command handler lifecycle contracts.

use crate::common::FocusManagerTestExt;
use client::bottom_panel::handler::CommandHandler;
use client::config::binds::config::{
    AppKeybindings, ColorsConfig, CommandAliases, Config, EditorConfig,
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
        keybindings: AppKeybindings::default(),
        colors: ColorsConfig::default(),
        i18n: Default::default(),
        editor: EditorConfig::default(),
        picker: Default::default(),
        key_menu: Default::default(),
        ledger: Default::default(),
        ui_guide: Default::default(),
        commands: CommandAliases::default(),
        date_words: Default::default(),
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
        Some(FocusTarget::Overlay(
            client::focus_manager::Control::CommandBar
        ))
    ));
}

#[test]
fn command_bar_close_clears_input_message_and_restores_page_focus() {
    let mut state = app_state();
    let mut orchestrator = crate::common::input_orchestrator();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();
    orchestrator.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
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
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login)
        )))
    ));
}

#[test]
fn find_file_close_deactivates_navigation_state() {
    let mut state = app_state();
    let mut orchestrator = crate::common::input_orchestrator();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();
    navigation.activate_find_file(vec!["profile/table".to_string()]);
    orchestrator.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::FindFilePalette,
    ));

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
        Some(FocusTarget::Overlay(
            client::focus_manager::Control::FindFilePalette
        ))
    ));
}

#[test]
fn command_bar_route_char_backspace_and_submit_use_command_input() {
    let mut state = app_state();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();

    assert!(matches!(
        route_char(
            &FocusTarget::Overlay(client::focus_manager::Control::CommandBar),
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
            &FocusTarget::Overlay(client::focus_manager::Control::CommandBar),
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert_eq!(state.interaction.command_input.text(), "");

    assert!(matches!(
        route_char(
            &FocusTarget::Overlay(client::focus_manager::Control::CommandBar),
            'q',
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert_eq!(state.interaction.command_input.text(), "q");
    assert!(matches!(
        route_submit(&FocusTarget::Overlay(client::focus_manager::Control::CommandBar), &mut state, &mut navigation),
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
            &FocusTarget::Overlay(client::focus_manager::Control::FindFilePalette),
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
            &FocusTarget::Overlay(client::focus_manager::Control::FindFilePalette),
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
        route_submit(&FocusTarget::Overlay(client::focus_manager::Control::FindFilePalette), &mut state, &mut navigation),
        OverlayInputResult::Submit(OverlaySubmission::NavigateToPath(path)) if path == "profile/invoices"
    ));

    assert!(matches!(
        route_backspace(
            &FocusTarget::Overlay(client::focus_manager::Control::FindFilePalette),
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
            &FocusTarget::Overlay(client::focus_manager::Control::SearchPalette),
            's',
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert!(matches!(
        route_navigation(
            &FocusTarget::Overlay(client::focus_manager::Control::SearchPalette),
            NavigationDirection::Up,
            &mut navigation
        ),
        OverlayInputResult::Consumed
    ));
    assert!(matches!(
        route_submit(
            &FocusTarget::Overlay(client::focus_manager::Control::SearchPalette),
            &mut state,
            &mut navigation
        ),
        OverlayInputResult::Close
    ));
}

#[test]
fn non_input_overlays_are_not_handled_by_overlay_input_router() {
    let mut state = app_state();
    let mut resolver = command_resolver();
    let mut navigation = NavigationState::new();

    assert!(!is_input_overlay(&FocusTarget::Overlay(
        client::focus_manager::Control::Sidebar
    )));
    assert!(matches!(
        route_char(
            &FocusTarget::Overlay(client::focus_manager::Control::Sidebar),
            'x',
            &mut state,
            &mut resolver,
            &mut navigation
        ),
        OverlayInputResult::NotHandled
    ));
}
