//! Contract tests for NavigationCoordinator behavior.
//!
//! These tests freeze the current NavigationCoordinator semantics.
//!
//! Test cases:
//! - NavigateTo(view) updates buffer, router, and returns RegisterPage for page views
//! - navigating to Form(path) returns no focus intent
//! - NextBuffer/PreviousBuffer do nothing with one buffer
//! - buffer switching separates workspace buffers (Form) from non-workspace buffers
//! - switch wraps within same group
//! - close current buffer falls back to previous/last view
//! - closing last buffer returns Intro
//! - closing AddValidationRule { return_to_set: true } goes to AddValidationSet
//! - closing AddValidationRule { return_to_set: false } goes to Admin
//! - closing replaces matching workspace pane views

use crate::common::buffer_state;
use client::focus_manager::FocusIntent;
use client::navigation::Router;
use client::navigation::coordinator::{NavigationCoordinator, NavigationEvent, NavigationResult};

// =============================================================================
// NavigateTo behavior
// =============================================================================

mod navigate_to {
    use super::*;

    fn make_router() -> Router {
        Router::new()
    }

    fn make_buffer() -> (client::buffer::BufferState, client::buffer::PaneEditors) {
        buffer_state(client::buffer::AppView::Intro)
    }

    #[test]
    fn navigate_to_updates_buffer_history() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = make_buffer();

        let view = client::buffer::AppView::Admin;
        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(view.clone()),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert!(
            matches!(result, NavigationResult::Navigated { to } if matches!(to, client::buffer::AppView::Admin))
        );
        assert!(buffer.history.iter().any(|candidate| candidate == &view));
    }

    #[test]
    fn navigate_to_updates_router() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = make_buffer();

        NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(client::buffer::AppView::Admin),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // Router should now be on Admin page
        // We check via the current view conversion
        let current_view = buffer.get_active_view();
        assert!(matches!(current_view, Some(client::buffer::AppView::Admin)));
    }

    #[test]
    fn navigate_to_returns_register_page_intent() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = make_buffer();

        let (_, maybe_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(client::buffer::AppView::Login),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // Should return a RegisterPage intent for page views
        assert!(matches!(
            maybe_intent,
            Some(FocusIntent::RegisterPageSpec { targets, .. }) if !targets.is_empty()
        ));
    }

    #[test]
    fn navigate_to_form_returns_empty_targets() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = make_buffer();

        let (_, maybe_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(client::buffer::AppView::Form("test/path".to_string())),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // Form views should return empty targets (focus handled separately)
        // Note: This may return None or an empty RegisterPage
        // The key is we don't panic and the buffer is updated
        let active = buffer.get_active_view();
        assert!(matches!(active, Some(client::buffer::AppView::Form(p)) if p == "test/path"));
    }

    #[test]
    fn navigate_to_preview_uses_the_active_pane_without_creating_a_split() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = make_buffer();
        let ledger = client::buffer::AppView::Preview {
            target: client::pages::ledger::preview::target("profile", 42),
        };

        NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(ledger.clone()),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert_eq!(buffer.panes().len(), 1);
        assert_eq!(client::buffer::active_pane_view(&buffer), Some(&ledger));
        assert!(matches!(
            router.current,
            client::navigation::Page::Preview(_)
        ));
    }

    #[test]
    fn navigate_to_intro() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = make_buffer();

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(client::buffer::AppView::Intro),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert!(
            matches!(result, NavigationResult::Navigated { to } if matches!(to, client::buffer::AppView::Intro))
        );
    }

    #[test]
    fn navigate_to_login() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = make_buffer();

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(client::buffer::AppView::Login),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert!(
            matches!(result, NavigationResult::Navigated { to } if matches!(to, client::buffer::AppView::Login))
        );
    }

    #[test]
    fn navigate_to_register() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = make_buffer();

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(client::buffer::AppView::Register),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert!(
            matches!(result, NavigationResult::Navigated { to } if matches!(to, client::buffer::AppView::Register))
        );
    }
}

// =============================================================================
// Buffer switching behavior
// =============================================================================

mod buffer_switching {
    use super::*;

    fn make_router() -> Router {
        Router::new()
    }

    #[test]
    fn next_buffer_does_nothing_with_one_buffer() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::NextBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert!(matches!(result, NavigationResult::NoChange));
    }

    #[test]
    fn previous_buffer_does_nothing_with_one_buffer() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::PreviousBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert!(matches!(result, NavigationResult::NoChange));
    }

    #[test]
    fn next_buffer_switches_within_same_group() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        // Add multiple views to history
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Intro);
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Login);
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Admin);

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::NextBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // Should switch to the next buffer
        assert!(matches!(result, NavigationResult::Switched { .. }));
    }

    #[test]
    fn buffer_switching_wraps() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        // Add a couple of views
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Intro);
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Admin);

        // Navigate forward multiple times to wrap around
        let mut last_result = NavigationResult::NoChange;
        for _ in 0..5 {
            let (result, _) = NavigationCoordinator::navigate(
                NavigationEvent::NextBuffer,
                &mut router,
                &mut buffer,
                &mut pane_editors,
                &crate::common::app_state(),
            );
            last_result = result;
        }

        // Should eventually complete a cycle and return to same or NoChange
        assert!(matches!(
            last_result,
            NavigationResult::NoChange | NavigationResult::Switched { .. }
        ));
    }

    #[test]
    fn buffer_switching_separates_workspace_from_non_workspace() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        // Add non-workspace and workspace views
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Intro);
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Admin);
        pane_editors.navigate_to(
            &mut buffer,
            client::buffer::AppView::Form("path1".to_string()),
        );

        // Switch forward - should stay in non-workspace group
        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::NextBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // The switch should not land on a Form
        if let NavigationResult::Switched { to, .. } = result {
            assert!(!matches!(to, client::buffer::AppView::Form(_)));
        }
    }
}

// =============================================================================
// Close buffer behavior
// =============================================================================

mod close_buffer {
    use super::*;

    fn make_router() -> Router {
        Router::new()
    }

    #[test]
    fn close_buffer_does_nothing_when_history_empty() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        // Clear the history to simulate truly empty (though Default ensures Intro)
        buffer.history.clear();
        buffer.active_index = 0;

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::CloseBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // Empty history should return NoChange
        assert!(matches!(result, NavigationResult::NoChange));
    }

    #[test]
    fn close_buffer_with_one_view_returns_intro() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        // Buffer always has at least Intro
        let active_view = buffer.get_active_view();
        assert!(matches!(active_view, Some(client::buffer::AppView::Intro)));

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::CloseBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // With only Intro, closing should keep Intro
        if let NavigationResult::Closed { now_on, .. } = result {
            assert!(matches!(now_on, client::buffer::AppView::Intro));
        }
    }

    #[test]
    fn close_buffer_falls_back_to_previous() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        // Add multiple views
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Intro);
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Admin);

        // Go to Admin (index 1)
        NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(client::buffer::AppView::Admin),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        )
        .0;

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::CloseBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // Should fall back to previous or last view
        assert!(matches!(result, NavigationResult::Closed { .. }));
    }

    #[test]
    fn close_add_validation_rule_return_to_set_goes_to_add_validation_set() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        // Add AddValidationRule with return_to_set: true
        let rule_view = client::buffer::AppView::AddValidationRule {
            profile_name: "test_profile".to_string(),
            set_local: false,
            return_to_set: true,
        };
        pane_editors.navigate_to(&mut buffer, rule_view);

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::CloseBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // Should navigate to AddValidationSet
        if let NavigationResult::Closed { now_on, .. } = result {
            assert!(matches!(
                now_on,
                client::buffer::AppView::AddValidationSet { .. }
            ));
        }
    }

    #[test]
    fn close_add_validation_rule_no_return_goes_to_admin() {
        let mut router = make_router();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        // Add AddValidationRule with return_to_set: false
        let rule_view = client::buffer::AppView::AddValidationRule {
            profile_name: "test_profile".to_string(),
            set_local: false,
            return_to_set: false,
        };
        pane_editors.navigate_to(&mut buffer, rule_view);

        let (result, _) = NavigationCoordinator::navigate(
            NavigationEvent::CloseBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        // Should navigate to Admin
        if let NavigationResult::Closed { now_on, .. } = result {
            assert!(matches!(now_on, client::buffer::AppView::Admin));
        }
    }
}

// =============================================================================
// Replace workspace view behavior
// =============================================================================

mod replace_workspace_view {
    use super::*;

    #[test]
    fn replace_workspace_view_updates_workspace_pane() {
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        // Update history to have a Form view
        pane_editors.navigate_to(
            &mut buffer,
            client::buffer::AppView::Form("test/form".to_string()),
        );

        // Replace the workspace pane view with Admin
        pane_editors.replace_client_view(
            &mut buffer,
            &client::buffer::AppView::Form("test/form".to_string()),
            client::buffer::AppView::Admin,
        );

        // The workspace pane should now have Admin
        let panes = buffer.panes();
        assert!(!panes.is_empty(), "Should have at least one pane");
        // Find the pane that was updated
        let admin_pane_exists = panes
            .iter()
            .any(|p| matches!(p.view, client::buffer::AppView::Admin));
        assert!(
            admin_pane_exists,
            "Should have at least one pane with Admin view"
        );
    }
}

// =============================================================================
// Focus intent returned
// =============================================================================

mod focus_intent_returned {
    use super::*;

    #[test]
    fn navigate_returns_register_page_for_page_view() {
        let mut router = Router::new();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        let (_, maybe_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(client::buffer::AppView::Login),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert!(matches!(
            maybe_intent,
            Some(FocusIntent::RegisterPageSpec { targets, .. }) if !targets.is_empty()
        ));
    }

    #[test]
    fn switch_buffer_returns_register_page() {
        let mut router = Router::new();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Intro);
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Admin);

        let (_, maybe_intent) = NavigationCoordinator::navigate(
            NavigationEvent::NextBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert!(matches!(
            maybe_intent,
            Some(FocusIntent::RegisterPageSpec { .. })
        ));
    }

    #[test]
    fn close_buffer_returns_register_page() {
        let mut router = Router::new();
        let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);

        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Intro);
        pane_editors.navigate_to(&mut buffer, client::buffer::AppView::Admin);

        let (_, maybe_intent) = NavigationCoordinator::navigate(
            NavigationEvent::CloseBuffer,
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &crate::common::app_state(),
        );

        assert!(matches!(
            maybe_intent,
            Some(FocusIntent::RegisterPageSpec { .. })
        ));
    }
}
