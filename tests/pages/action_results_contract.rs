//! Page action result contracts for navigation and side-effect AppAction values.

use client::buffer::AppView;
use client::executor::action::AppAction;
use client::executor::handler::ActionHandler;
use client::focus_manager::FocusTarget;
use client::interaction::action::{KeybindAction, ResolvedAction};
use client::pages::add_logic::state::{AddLogicButton, AddLogicPageState};
use client::pages::add_table::state::{AddTableButton, AddTablePageState};
use client::pages::add_validation::state::{AddValidationButton, AddValidationPageState};
use client::pages::add_validation_rule::state::{
    AddValidationRuleButton, AddValidationRulePageState,
};
use client::pages::add_validation_rule_picker::state::{
    AddValidationRulePickerButton, AddValidationRulePickerPageState,
};
use client::pages::admin::admin::state::AdminButton;
use client::pages::admin::{AdminState, NonAdminState};
use client::pages::auth::{AuthButton, AuthPageState};
use client::pages::intro::{IntroButton, IntroState};
use client::pages::login::{LoginButton, LoginFormState};
use client::pages::register::{RegisterButton, RegisterFormState};

use crate::common::app_state;

fn app_action(result: client::executor::handler::PageOutcome) -> Option<AppAction> {
    result.app_action()
}

#[test]
fn intro_buttons_create_expected_actions() {
    let mut page = IntroState::default();

    assert!(matches!(
        app_action(page.handle_button(IntroButton::Admin.into()).unwrap()),
        Some(AppAction::Navigate(AppView::Admin))
    ));
    assert!(matches!(
        app_action(page.handle_button(IntroButton::Auth.into()).unwrap()),
        Some(AppAction::Navigate(AppView::Auth))
    ));
    assert!(matches!(
        app_action(page.handle_button(IntroButton::Continue.into()).unwrap()),
        Some(AppAction::ContinueSelectedProfile)
    ));
    assert!(matches!(
        app_action(
            page.handle_button(IntroButton::DocumentArchive.into())
                .unwrap()
        ),
        Some(AppAction::OpenDocumentArchive)
    ));
    assert!(matches!(
        app_action(page.handle_button(IntroButton::PostingTemplates.into()).unwrap()),
        Some(AppAction::OpenPostingTemplates)
    ));
    assert!(matches!(
        app_action(page.handle_button(IntroButton::Keybindings.into()).unwrap()),
        Some(AppAction::Navigate(AppView::Keybindings))
    ));
}

#[test]
fn auth_buttons_create_expected_actions() {
    let mut page = AuthPageState;

    for (button, expected) in [
        (AuthButton::Login, AppView::Login),
        (AuthButton::Register, AppView::Register),
        (AuthButton::ChangePassword, AppView::ChangePassword),
        (AuthButton::ResetPassword, AppView::ResetPassword),
        (AuthButton::Return, AppView::Intro),
    ] {
        match app_action(page.handle_button(button.into()).unwrap()) {
            Some(AppAction::ReplaceCurrentBuffer(actual)) => assert_eq!(actual, expected),
            other => panic!("expected buffer replacement action, got {other:?}"),
        }
    }

    assert!(matches!(
        app_action(page.handle_button(AuthButton::Logout.into()).unwrap()),
        Some(AppAction::Logout)
    ));
}

#[test]
fn login_secondary_button_is_resolved_from_auth_state() {
    let mut page = LoginFormState::new();

    assert!(matches!(
        app_action(page.handle_button(LoginButton::Return.into()).unwrap()),
        Some(AppAction::LoginSecondary)
    ));
}

#[test]
fn login_save_with_empty_username_shows_dialog() {
    let mut page = LoginFormState::new();
    let result = page
        .handle_action(
            &app_state(),
            &FocusTarget::Button(client::focus_manager::Control::Button(
                (LoginButton::Login).into(),
            )),
            &ResolvedAction::Keybind(KeybindAction::Save),
        )
        .unwrap();

    assert!(matches!(
        result.app_action(),
        Some(AppAction::ShowDialog { title, .. }) if title == "Login Error"
    ));
}

#[test]
fn register_return_button_replaces_current_buffer_with_auth() {
    let mut page = RegisterFormState::new();

    assert!(matches!(
        app_action(page.handle_button(RegisterButton::Return.into()).unwrap()),
        Some(AppAction::ReplaceCurrentBuffer(AppView::Auth))
    ));
}

#[test]
fn register_submit_with_empty_fields_shows_dialog() {
    let mut page = RegisterFormState::new();

    assert!(matches!(
        app_action(page.handle_button(RegisterButton::Register.into()).unwrap()),
        Some(AppAction::TriggerRegister {
            username,
            email,
            password,
            password_confirmation,
            timezone,
            phone_country,
        }) if username.is_empty()
            && email.is_empty()
            && password.is_empty()
            && password_confirmation.is_empty()
            && timezone.is_empty()
            && phone_country.is_empty()
    ));
}

#[test]
fn admin_logout_replaces_current_buffer_with_intro() {
    let mut page = AdminState::default();

    assert!(matches!(
        app_action(page.handle_button(AdminButton::Logout.into()).unwrap()),
        Some(AppAction::ReplaceCurrentBuffer(AppView::Intro))
    ));
}

#[test]
fn admin_add_table_without_selection_opens_new_profile_flow() {
    let mut page = AdminState::default();

    assert!(matches!(
        app_action(page.handle_button(AdminButton::AddTable.into()).unwrap()),
        Some(AppAction::OpenAddTable { profile_name }) if profile_name.is_empty()
    ));
}

#[test]
fn non_admin_selects_profile_from_shared_app_state() {
    let mut page = NonAdminState::default();
    page.profiles = vec!["books".to_string(), "billing".to_string()];
    page.profile_list_state.select(Some(1));
    let state = app_state();

    let result = page
        .handle_action(
            &state,
            &FocusTarget::SectionItem {
                section: tui_pages::SectionId(0),
                item: 1,
            },
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .unwrap();

    assert!(matches!(
        result.app_action(),
        Some(AppAction::SetSelectedProfile { profile_name })
            if profile_name.as_deref() == Some("billing")
    ));
}

#[test]
fn non_admin_deselects_profile_from_shared_app_state() {
    let mut page = NonAdminState::default();
    page.profiles = vec!["books".to_string(), "billing".to_string()];
    page.profile_list_state.select(Some(1));
    let mut state = app_state();
    state.selected_profile = Some("billing".to_string());

    let result = page
        .handle_action(
            &state,
            &FocusTarget::SectionItem {
                section: tui_pages::SectionId(0),
                item: 1,
            },
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .unwrap();

    assert!(matches!(
        result.app_action(),
        Some(AppAction::SetSelectedProfile { profile_name: None })
    ));
}

#[test]
fn add_table_cancel_closes_current_buffer() {
    let mut page = AddTablePageState::new("profile".to_string());

    assert!(matches!(
        app_action(page.handle_button(AddTableButton::Cancel.into()).unwrap()),
        Some(AppAction::CloseCurrentBuffer)
    ));
}

#[test]
fn add_validation_cancel_closes_current_buffer() {
    let mut page = AddValidationPageState::new(
        "profile".to_string(),
        1,
        "table".to_string(),
        "column".to_string(),
    );

    assert!(matches!(
        app_action(
            page.handle_button(AddValidationButton::Cancel.into())
                .unwrap()
        ),
        Some(AppAction::CloseCurrentBuffer)
    ));
}

#[test]
fn add_validation_rule_cancel_closes_current_buffer() {
    let mut page = AddValidationRulePageState::new("profile".to_string(), false, false);

    assert!(matches!(
        app_action(
            page.handle_button(AddValidationRuleButton::Cancel.into())
                .unwrap()
        ),
        Some(AppAction::CloseCurrentBuffer)
    ));
}

#[test]
fn add_validation_rule_picker_back_replaces_current_buffer_with_validation_set() {
    let mut page = AddValidationRulePickerPageState::new("profile".to_string());

    assert!(matches!(
        app_action(page.handle_button(AddValidationRulePickerButton::Back.into()).unwrap()),
        Some(AppAction::ReplaceCurrentBuffer(AppView::AddValidationSet { profile_name })) if profile_name == "profile"
    ));
}

#[test]
fn add_logic_cancel_closes_current_buffer() {
    let mut page = AddLogicPageState::new(
        "profile".to_string(),
        1,
        "table".to_string(),
        "column".to_string(),
    );

    assert!(matches!(
        app_action(page.handle_button(AddLogicButton::Cancel.into()).unwrap()),
        Some(AppAction::CloseCurrentBuffer)
    ));
}

use crate::common::PageOutcomeExt as _;

#[test]
fn posting_templates_use_configured_save_revert_and_picker_actions() {
    use client::interaction::action::KeybindActionCommand;
    use client::pages::posting_templates::{state::Action, widgets::page_action};
    for (binding, expected) in [
        (KeybindAction::Save, Action::Save),
        (KeybindAction::SaveAndNextEntry, Action::Save),
        (KeybindAction::Revert, Action::Revert),
        (KeybindAction::CommandLine(KeybindActionCommand::PickerToggle), Action::PickField),
    ] {
        assert_eq!(page_action(&ResolvedAction::Keybind(binding)), Some(expected));
    }
    assert_eq!(page_action(&ResolvedAction::Keybind(KeybindAction::NextEntry)), None);
}
