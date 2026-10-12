//! Combined navigation, buffer, router, and focus registration contracts.

use crate::common::FocusManagerTestExt;
use crate::common::buffer_state;
use client::buffer::AppView;
use client::focus_manager::ClientFocusManager;
use client::focus_manager::{FocusIntent, FocusManagerExt, FocusTarget};
use client::navigation::coordinator::{NavigationCoordinator, NavigationEvent, NavigationResult};
use client::navigation::{Page, Router};

fn apply_intent(orchestrator: &mut ClientFocusManager, intent: Option<FocusIntent>) {
    if let Some(intent) = intent {
        orchestrator.apply_client_focus_intent(intent);
    }
}

#[test]
fn navigate_to_page_updates_buffer_router_and_focus_together() {
    let mut router = Router::new();
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut orchestrator = crate::common::input_orchestrator();

    let (result, intent) = NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(AppView::Login),
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    apply_intent(&mut orchestrator, intent);

    assert!(matches!(
        result,
        NavigationResult::Navigated { to: AppView::Login }
    ));
    assert_eq!(buffer.get_active_view(), Some(&AppView::Login));
    assert!(matches!(router.current, Page::Login(_)));
    assert!(matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    ));
}

#[test]
fn navigate_to_form_updates_buffer_router_without_focus_registration() {
    let mut router = Router::new();
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);

    let (result, intent) = NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(AppView::Form("profile/table".to_string())),
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    apply_intent(&mut orchestrator, intent);

    assert!(matches!(
        result,
        NavigationResult::Navigated {
            to: AppView::Form(_)
        }
    ));
    assert_eq!(
        buffer.get_active_view(),
        Some(&AppView::Form("profile/table".to_string()))
    );
    assert!(matches!(router.current, Page::Form(ref path) if path == "profile/table"));
    assert!(matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login)
        )))
    ));
}

#[test]
fn navigate_to_form_reuses_existing_same_path_form_buffer() {
    let mut router = Router::new();
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let (_, instance) = pane_editors.open_form_buffer(&mut buffer, "profile/table".to_string());
    NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(AppView::Admin),
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );

    let (result, _) = NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(AppView::Form("profile/table".to_string())),
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );

    assert!(matches!(
        result,
        NavigationResult::Navigated {
            to: AppView::FormBuffer { ref path, .. }
        } if path == "profile/table"
    ));
    assert!(matches!(
        buffer.get_active_view(),
        Some(AppView::FormBuffer { path, .. }) if path == "profile/table"
    ));
    assert_eq!(pane_editors.active(&buffer), Some(&instance));
    assert!(matches!(router.current, Page::Form(ref path) if path == "profile/table"));
}

#[test]
fn switch_buffer_restores_router_and_focus_for_page_views() {
    let mut router = Router::new();
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut orchestrator = crate::common::input_orchestrator();

    NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(AppView::Login),
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(AppView::Register),
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );

    let (result, intent) = NavigationCoordinator::navigate(
        NavigationEvent::PreviousBuffer,
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    apply_intent(&mut orchestrator, intent);

    assert!(matches!(
        result,
        NavigationResult::Switched {
            from: AppView::Register,
            to: AppView::Login
        }
    ));
    assert_eq!(buffer.get_active_view(), Some(&AppView::Login));
    assert!(matches!(router.current, Page::Login(_)));
    assert!(matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    ));
}

#[test]
fn close_buffer_falls_back_to_previous_view_and_registers_focus() {
    let mut router = Router::new();
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut orchestrator = crate::common::input_orchestrator();

    NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(AppView::Login),
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(AppView::Register),
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );

    let (result, intent) = NavigationCoordinator::navigate(
        NavigationEvent::CloseBuffer,
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    apply_intent(&mut orchestrator, intent);

    assert!(matches!(
        result,
        NavigationResult::Closed {
            closed: AppView::Register,
            now_on: AppView::Login
        }
    ));
    assert_eq!(buffer.get_active_view(), Some(&AppView::Login));
    assert!(matches!(router.current, Page::Login(_)));
    assert!(matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    ));
}

#[test]
fn close_add_validation_rule_prefers_validation_set_return_target() {
    let mut router = Router::new();
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut orchestrator = crate::common::input_orchestrator();
    let profile_name = "profile".to_string();

    NavigationCoordinator::navigate(
        NavigationEvent::NavigateTo(AppView::AddValidationRule {
            profile_name: profile_name.clone(),
            set_local: false,
            return_to_set: true,
        }),
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );

    let (result, intent) = NavigationCoordinator::navigate(
        NavigationEvent::CloseBuffer,
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    apply_intent(&mut orchestrator, intent);

    assert!(matches!(
        result,
        NavigationResult::Closed {
            closed: AppView::AddValidationRule { .. },
            now_on: AppView::AddValidationSet { .. }
        }
    ));
    assert_eq!(
        buffer.get_active_view(),
        Some(&AppView::AddValidationSet { profile_name })
    );
    assert!(matches!(router.current, Page::AddValidationSet(_)));
    assert!(orchestrator.current_target().is_some());
}
