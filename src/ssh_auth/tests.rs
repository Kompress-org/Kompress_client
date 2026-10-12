use super::state::{Fields, Mode, Operation, SshButton, SshPage};
use crate::{
    buffer::AppView,
    executor::{action::AppAction, handler::ActionHandler},
    focus_manager::FocusTarget,
};
use tui_pages::canvas::{DataProvider, SuggestionTrigger};

#[test]
fn key_picker_suggestions_keep_ids_separate_from_labels() {
    let mut fields = Fields::new(Mode::Manage);
    fields.agent_keys = vec![
        (
            "SHA256:first".into(),
            "ecdsa-sha2-nistp256 SHA256:first".into(),
        ),
        ("SHA256:second".into(), "ssh-ed25519 SHA256:second".into()),
    ];
    fields.registered_keys = vec![("key-id".into(), "Accountant laptop SHA256:first".into())];
    assert!(matches!(
        fields.suggestion_trigger(1),
        SuggestionTrigger::WhenFieldStarts
    ));
    let matches = fields.fetch_suggestions_sync(1, "ecdsa");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].value_to_store, "SHA256:first");
    let matches = fields.fetch_suggestions_sync(5, "laptop");
    assert_eq!(matches[0].value_to_store, "key-id");
    fields.set_field_value(5, matches[0].value_to_store.clone());
    fields.set_field_value(3, "password".into());
    assert!(fields.validate(Operation::Remove).is_ok());
}
#[test]
fn changing_agent_or_account_invalidates_the_previous_selection() {
    let mut fields = Fields::new(Mode::Manage);
    fields.agent_keys = vec![("fingerprint".into(), "label".into())];
    fields.set_field_value(1, "fingerprint".into());
    fields.set_field_value(0, "/different/socket".into());
    assert!(fields.agent_keys.is_empty());
    assert!(fields.agent_key.is_empty());
    fields.registered_keys = vec![("key-id".into(), "label".into())];
    fields.set_field_value(5, "key-id".into());
    fields.set_field_value(4, "another-account".into());
    assert!(fields.registered_keys.is_empty());
    assert!(fields.registered_key.is_empty());
    assert!(fields.validate(Operation::Remove).is_err());
}
#[test]
fn passwords_are_masked_and_removed_from_authoritative_editor_state() {
    let mut page = SshPage::new(Mode::Manage);
    page.editor
        .data_provider_mut()
        .set_field_value(3, "sensitive".into());
    assert_eq!(
        page.editor.data_provider().display_value(3),
        Some("•••••••••")
    );
    assert!(!format!("{:?}", page.editor.data_provider()).contains("sensitive"));
    page.replace_fields(page.editor.data_provider().clone());
    assert_eq!(page.editor.data_provider().field_value(3), "");
    assert_eq!(page.editor.data_provider().display_value(3), Some(""));
}
#[test]
fn login_requires_explicit_key_choice_and_uses_framework_actions() {
    let mut page = SshPage::new(Mode::Login);
    let fields = page.editor.data_provider_mut();
    fields.set_field_value(0, "accountant".into());
    fields.agent_keys = vec![
        ("first".into(), "First".into()),
        ("second".into(), "Second".into()),
    ];
    assert!(
        page.handle_button(SshButton::Login.into())
            .unwrap()
            .app_action()
            .is_none()
    );
    page.editor
        .data_provider_mut()
        .set_field_value(2, "second".into());
    assert!(matches!(
        page.handle_button(SshButton::Login.into())
            .unwrap()
            .app_action(),
        Some(AppAction::SshAuth(Operation::Login))
    ));
    assert!(
        page.handle_button(SshButton::Remove.into())
            .unwrap()
            .app_action()
            .is_none()
    );
    assert!(
        page.page_spec()
            .focus_targets
            .contains(&FocusTarget::Component(crate::focus_manager::FORM_EDITOR))
    );
    assert!(
        page.page_spec()
            .focus_targets
            .contains(&FocusTarget::Button((SshButton::Login).into()))
    );
}
#[test]
fn navigation_protects_management_and_preserves_ssh_screen_identity() {
    use crate::navigation::Router;
    use crate::state::pages::auth::{UserRole, normalize_view_for_role};
    assert_eq!(
        normalize_view_for_role(&AppView::SshKeys, None),
        AppView::Login
    );
    assert_eq!(
        normalize_view_for_role(&AppView::SshLogin, None),
        AppView::SshLogin
    );
    assert_eq!(
        normalize_view_for_role(
            &AppView::SshKeys,
            Some(&UserRole::Data("accountant".into()))
        ),
        AppView::SshKeys
    );
    let mut router = Router::new();
    router.load(&AppView::SshLogin);
    assert_eq!(router.current_as_view(), AppView::SshLogin);
    router.load(&AppView::SshKeys);
    assert_eq!(router.current_as_view(), AppView::SshKeys);
}
#[tokio::test]
async fn leaving_a_screen_aborts_its_in_flight_work() {
    let mut page = SshPage::new(Mode::Manage);
    let task = tokio::spawn(std::future::pending::<anyhow::Result<super::logic::Outcome>>());
    let abort = task.abort_handle();
    page.pending = Some(task);
    assert!(
        page.handle_button(SshButton::Register.into())
            .unwrap()
            .app_action()
            .is_none()
    );
    drop(page);
    tokio::task::yield_now().await;
    assert!(abort.is_finished());
}

#[cfg(test)]
use crate::executor::handler::tests::PageOutcomeExt as _;
