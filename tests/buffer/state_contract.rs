// tests/buffer/state_contract.rs
//!
//! Contract tests for BufferState behavior.
//!
//! These tests freeze the buffer/navigation semantics so changes to BufferState
//! behavior will be caught as regressions.
//!
//! Test cases:
//! - Default state starts with Intro
//! - update_history moves active_index
//! - get_active_view returns correct view
//! - close_active_buffer behavior
//! - Intro-only close falls back correctly
//! - Split/panes management with EXACT assertions
//! - Focus pane cycling
//! - Form path identity preservation
//! - sanitize_for_role normalization
//! - display_name_with_context behavior

use client::buffer::{AppView, BufferState, PrintPreviewData};
use client::editor_instance::EditorInstanceId;
use client::state::pages::auth::{UserRole, normalize_view_for_role};
use tui_pages::{PaneId, PaneSplit};

// =============================================================================
// Default state
// =============================================================================

#[test]
fn default_state_starts_with_intro() {
    let state = BufferState::default();

    assert_eq!(state.history.len(), 1);
    assert_eq!(state.active_index, 0);
    assert!(matches!(state.get_active_view(), Some(&AppView::Intro)));
}

#[test]
fn default_state_has_no_split() {
    let state = BufferState::default();

    assert!(!state.is_split());
    assert!(state.split_direction().is_none());
}

#[test]
fn default_state_single_pane() {
    let state = BufferState::default();

    assert_eq!(state.panes().len(), 1);
    assert_eq!(state.active_pane_index(), 0);
}

// =============================================================================
// update_history behavior
// =============================================================================

#[test]
fn update_history_with_new_view_appends() {
    let mut state = BufferState::default();
    let new_view = AppView::Login;

    state.update_history(new_view.clone());

    assert_eq!(state.history.len(), 2);
    assert_eq!(state.active_index, 1);
    assert!(matches!(state.get_active_view(), Some(&AppView::Login)));
}

#[test]
fn update_history_with_existing_view_moves_index() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);
    state.update_history(AppView::Admin);

    // Add Login again
    state.update_history(AppView::Login);

    // Should move back to existing Login at index 1
    assert_eq!(state.active_index, 1);
}

#[test]
fn update_history_deduplicates_when_view_exists() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);
    state.update_history(AppView::Admin);
    state.update_history(AppView::Login);

    // update_history with existing view just moves index, doesn't duplicate
    // - Start: history=[Intro], active_index=0
    // - update Login: history=[Intro, Login], active_index=1
    // - update Admin: history=[Intro, Login, Admin], active_index=2
    // - update Login: existing pos=1, active_index=1
    assert_eq!(state.history.len(), 3);
    assert_eq!(state.active_index, 1);
}

#[test]
fn update_history_preserves_order() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);
    state.update_history(AppView::Admin);
    state.update_history(AppView::NonAdmin);

    assert_eq!(state.active_index, 3);
    assert_eq!(state.history.len(), 4);
    assert!(matches!(state.get_active_view(), Some(&AppView::NonAdmin)));
}

#[test]
fn update_history_preserves_active_form_buffer_for_same_path_form_view() {
    let mut state = BufferState::default();
    let (_, instance) = state.open_form_buffer("profile/table".to_string());

    state.update_history(AppView::Form("profile/table".to_string()));

    assert!(matches!(
        state.get_active_view(),
        Some(AppView::FormBuffer { path, .. }) if path == "profile/table"
    ));
    assert_eq!(state.active_editor_instance(), Some(&instance));
    assert_eq!(state.history.len(), 2);
}

#[test]
fn update_history_reuses_existing_form_buffer_for_same_path_form_view() {
    let mut state = BufferState::default();
    let (_, instance) = state.open_form_buffer("profile/table".to_string());
    state.update_history(AppView::Admin);

    state.update_history(AppView::Form("profile/table".to_string()));

    assert!(matches!(
        state.get_active_view(),
        Some(AppView::FormBuffer { path, .. }) if path == "profile/table"
    ));
    assert_eq!(state.active_editor_instance(), Some(&instance));
    assert_eq!(state.history.len(), 3);
}

#[test]
fn update_history_reuses_print_preview_for_same_document_run_id() {
    let mut state = BufferState::default();
    let mut old_data = PrintPreviewData::empty();
    old_data.document_run_id = 42;
    old_data.version_number = 1;
    old_data.data_json = r#"{"value":"old"}"#.to_string();
    state.update_history(AppView::PrintPreview { data: old_data });

    let mut new_data = PrintPreviewData::empty();
    new_data.document_run_id = 42;
    new_data.version_number = 2;
    new_data.data_json = r#"{"value":"new"}"#.to_string();
    state.update_history(AppView::PrintPreview {
        data: new_data.clone(),
    });

    assert_eq!(state.history.len(), 2);
    assert_eq!(state.active_index, 1);
    assert_eq!(
        state.get_active_view(),
        Some(&AppView::PrintPreview { data: new_data })
    );
}

// =============================================================================
// get_active_view behavior
// =============================================================================

#[test]
fn get_active_view_returns_none_when_empty() {
    let mut state = BufferState::default();
    state.history.clear();
    state.active_index = 0;

    assert!(state.get_active_view().is_none());
}

#[test]
fn get_active_view_returns_correct_view() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);
    state.update_history(AppView::Admin);

    assert!(matches!(state.get_active_view(), Some(&AppView::Admin)));
}

// =============================================================================
// close_active_buffer behavior - with EXACT assertions
// =============================================================================

#[test]
fn close_active_buffer_removes_current_and_returns_to_previous() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);
    state.update_history(AppView::Admin);
    // Now at Admin (index 2)

    let result = state.close_active_buffer();

    // Should be at Login now (index 1)
    assert_eq!(state.active_index, 1);
    assert!(matches!(state.get_active_view(), Some(&AppView::Login)));
    assert!(result);
}

#[test]
fn close_active_buffer_with_single_buffer_resets_to_intro() {
    let mut state = BufferState::default();
    // Only Intro in history

    state.close_active_buffer();

    assert!(state.history.len() >= 1);
    assert!(matches!(state.get_active_view(), Some(&AppView::Intro)));
}

#[test]
fn close_active_buffer_returns_true_when_closed() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);

    let result = state.close_active_buffer();

    assert!(result);
}

#[test]
fn close_active_buffer_normalizes_index_when_out_of_bounds() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);
    // active_index is 1

    // After closing Login (index 1), should clamp to valid index
    state.close_active_buffer();

    assert_eq!(state.active_index, 0);
    assert!(matches!(state.get_active_view(), Some(&AppView::Intro)));
}

// =============================================================================
// close_buffer_with_intro_fallback behavior
// =============================================================================

#[test]
fn close_intro_with_single_buffer_returns_reset_message() {
    let mut state = BufferState::default();

    let result = state.close_buffer_with_intro_fallback(None);

    assert_eq!(result, "Intro buffer reset");
}

#[test]
fn close_non_intro_returns_closed_message() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);

    let result = state.close_buffer_with_intro_fallback(None);

    assert!(result.contains("Closed"));
    assert!(result.contains("Login"));
}

// =============================================================================
// Split/panes management - with EXACT split_direction assertions
// =============================================================================

#[test]
fn split_horizontal_sets_horizontal_direction() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);

    state.split_active_pane(PaneSplit::Horizontal);

    assert!(state.is_split());
    assert_eq!(state.split_direction(), Some(PaneSplit::Horizontal));
    assert_eq!(state.panes().len(), 2);
}

#[test]
fn split_vertical_sets_vertical_direction() {
    let mut state = BufferState::default();

    state.split_active_pane(PaneSplit::Vertical);

    assert!(state.is_split());
    assert_eq!(state.split_direction(), Some(PaneSplit::Vertical));
    assert_eq!(state.panes().len(), 2);
}

#[test]
fn ledger_preview_creates_vertical_sibling_without_stealing_focus() {
    let mut state = BufferState::default();
    state.update_history(AppView::Form("profile/invoice".to_string()));

    assert!(state.ensure_ledger_preview("profile", 42));

    assert_eq!(state.split_direction(), Some(PaneSplit::Vertical));
    assert_eq!(state.panes().len(), 2);
    assert_eq!(state.active_pane_index(), 0);
    assert!(matches!(
        &state.panes()[1].view,
        AppView::Ledger { profile_name, journal_id }
            if profile_name == "profile" && *journal_id == 42
    ));
}

#[test]
fn ensuring_visible_ledger_preview_is_idempotent() {
    let mut state = BufferState::default();
    state.update_history(AppView::Form("profile/invoice".to_string()));
    assert!(state.ensure_ledger_preview("profile", 42));

    assert!(!state.ensure_ledger_preview("profile", 42));
    assert_eq!(state.panes().len(), 2);
    assert_eq!(
        state
            .history
            .iter()
            .filter(|view| matches!(view, AppView::Ledger { journal_id: 42, .. }))
            .count(),
        0
    );
}

#[test]
fn existing_ledger_preview_switches_buffers_without_replacing_normal_panes() {
    let mut state = BufferState::default();
    state.update_history(AppView::Form("profile/invoice".to_string()));
    state.split_active_pane(PaneSplit::Horizontal);
    state.update_history(AppView::Form("profile/customer".to_string()));

    assert!(state.ensure_ledger_preview("profile", 42));
    assert_eq!(state.panes().len(), 3);
    let first_preview_pane = state
        .panes()
        .iter()
        .find(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 42, .. }))
        .map(|pane| pane.pane_id)
        .unwrap();
    assert!(state.ensure_ledger_preview("profile", 84));

    assert_eq!(state.panes().len(), 3);
    assert!(!state.panes().iter().any(|pane| pane.pane_id == first_preview_pane));
    assert!(!state
        .panes()
        .iter()
        .any(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 42, .. })));
    assert!(
        state
            .panes()
            .iter()
            .any(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 84, .. }))
    );
    assert!(state.panes().iter().any(|pane| matches!(
        &pane.view,
        AppView::Form(path) if path == "profile/invoice"
    )));
}

#[test]
fn automatic_ledger_preview_does_not_replace_manual_ledger_pane() {
    let mut state = BufferState::default();
    state.update_history(AppView::Form("profile/invoice".to_string()));
    state.split_active_pane(PaneSplit::Horizontal);
    state.update_history(AppView::Ledger {
        profile_name: "profile".to_string(),
        journal_id: 7,
    });
    state.focus_previous_pane();

    assert!(state.ensure_ledger_preview("profile", 42));
    assert!(state.ensure_ledger_preview("profile", 84));

    assert_eq!(state.panes().len(), 3);
    assert!(state
        .panes()
        .iter()
        .any(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 7, .. })));
    assert!(state
        .panes()
        .iter()
        .any(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 84, .. })));
}

#[test]
fn navigating_automatic_ledger_preview_to_normal_buffer_releases_it() {
    let mut state = BufferState::default();
    state.update_history(AppView::Form("profile/invoice".to_string()));
    assert!(state.ensure_ledger_preview("profile", 42));
    state.focus_next_pane();
    state.update_history(AppView::Scratch);
    state.focus_previous_pane();

    assert!(state.ensure_ledger_preview("profile", 84));

    assert_eq!(state.panes().len(), 3);
    assert!(state
        .panes()
        .iter()
        .any(|pane| matches!(&pane.view, AppView::Scratch)));
    assert!(state
        .panes()
        .iter()
        .any(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 84, .. })));
}

#[test]
fn split_preserves_active_view_in_new_pane() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);

    state.split_active_pane(PaneSplit::Horizontal);

    // EXACT: Both panes should have Login
    assert_eq!(state.panes().len(), 2);
    for pane in state.panes() {
        assert!(matches!(pane.view, AppView::Login));
    }
}

#[test]
fn split_active_pane_sets_active_to_new_pane() {
    let mut state = BufferState::default();

    state.split_active_pane(PaneSplit::Horizontal);

    // EXACT: New pane (inserted at active+1) should be active
    assert_eq!(state.active_pane_index(), 1);
}

#[test]
fn close_active_pane_removes_pane_and_clears_split() {
    let mut state = BufferState::default();
    state.split_active_pane(PaneSplit::Horizontal);

    let result = state.close_active_pane();

    assert!(result);
    assert_eq!(state.panes().len(), 1);
    assert!(!state.is_split());
    assert!(state.split_direction().is_none());
}

#[test]
fn close_active_pane_when_single_returns_false() {
    let mut state = BufferState::default();

    let result = state.close_active_pane();

    assert!(!result);
    assert_eq!(state.panes().len(), 1); // Original pane still there
}

#[test]
fn close_active_pane_clamps_index_when_removing_last() {
    let mut state = BufferState::default();
    state.split_active_pane(PaneSplit::Horizontal);
    // active = 1
    state.workspace.active_pane = 0; // Manually set to first

    state.close_active_pane();

    // After removing pane at index 0, active should clamp to 0
    assert_eq!(state.active_pane_index(), 0);
}

#[test]
fn close_active_pane_clears_split_when_last_two() {
    let mut state = BufferState::default();
    state.split_active_pane(PaneSplit::Horizontal);

    state.close_active_pane();

    assert!(!state.is_split());
}

#[test]
fn multiple_splits_create_multiple_panes() {
    let mut state = BufferState::default();

    state.split_active_pane(PaneSplit::Horizontal); // 2 panes
    state.split_active_pane(PaneSplit::Vertical); // 3 panes
    state.split_active_pane(PaneSplit::Horizontal); // 4 panes

    assert_eq!(state.panes().len(), 4);
}

// =============================================================================
// Focus pane cycling
// =============================================================================

#[test]
fn focus_next_pane_cycles_forward() {
    let mut state = BufferState::default();
    state.split_active_pane(PaneSplit::Horizontal);
    // active = 1

    state.focus_next_pane();

    // Should wrap to 0
    assert_eq!(state.active_pane_index(), 0);
}

#[test]
fn focus_next_pane_wraps_to_start() {
    let mut state = BufferState::default();
    state.split_active_pane(PaneSplit::Horizontal);
    state.workspace.active_pane = 0;

    state.focus_next_pane();

    // Should wrap to 1
    assert_eq!(state.active_pane_index(), 1);
}

#[test]
fn focus_previous_pane_cycles_backward() {
    let mut state = BufferState::default();
    state.split_active_pane(PaneSplit::Horizontal);

    state.focus_previous_pane();

    // Should wrap to 0
    assert_eq!(state.active_pane_index(), 0);
}

#[test]
fn focus_previous_pane_wraps_to_end() {
    let mut state = BufferState::default();
    state.split_active_pane(PaneSplit::Horizontal);
    state.workspace.active_pane = 0;

    state.focus_previous_pane();

    // Should wrap to 1
    assert_eq!(state.active_pane_index(), 1);
}

#[test]
fn focus_pane_returns_false_when_single_pane() {
    let mut state = BufferState::default();

    let next = state.focus_next_pane();
    let prev = state.focus_previous_pane();

    assert!(!next);
    assert!(!prev);
    assert_eq!(state.active_pane_index(), 0);
}

// =============================================================================
// Pane/editor instance behavior after switching active panes
// =============================================================================

#[test]
fn focus_next_pane_preserves_pane_views() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);
    state.split_active_pane(PaneSplit::Horizontal);
    // Both panes have Login

    state.focus_next_pane();

    // Views should be unchanged
    assert_eq!(state.panes().len(), 2);
    for pane in state.panes() {
        assert!(matches!(pane.view, AppView::Login));
    }
}

#[test]
fn focus_next_pane_updates_active_editor_instance() {
    let mut state = BufferState::default();
    state.update_history(AppView::Form("users/profile".to_string()));
    state.split_active_pane(PaneSplit::Horizontal);
    // Both panes have Form

    state.focus_next_pane();

    // active_editor_instance should reflect the newly active pane's Form view
    let instance = state.active_editor_instance();
    assert!(instance.is_some());
    assert_eq!(instance.unwrap().path(), "users/profile");
}

#[test]
fn pane_editor_instance_matches_pane_view() {
    let mut state = BufferState::default();

    // Start with Intro (no editor instance)
    assert!(state.active_editor_instance().is_none());

    // Navigate to Form
    state.update_history(AppView::Form("test/table".to_string()));
    assert!(state.active_editor_instance().is_some());
    assert_eq!(state.active_editor_instance().unwrap().path(), "test/table");

    // Navigate away from Form
    state.update_history(AppView::Login);
    assert!(state.active_editor_instance().is_none());
}

// =============================================================================
// replace_workspace_view behavior - with EXACT pane view assertions
// =============================================================================

#[test]
fn replace_workspace_view_updates_all_matching_panes() {
    let mut state = BufferState::default();
    state.split_active_pane(PaneSplit::Horizontal);
    // Both panes have Intro (current view)
    // History is still [Intro]

    state.replace_workspace_view(&AppView::Intro, AppView::Login);

    // EXACT: Both panes should have Login now
    assert_eq!(state.panes().len(), 2);
    for pane in state.panes() {
        assert!(matches!(pane.view, AppView::Login));
    }
}

#[test]
fn replace_workspace_view_only_affects_matching() {
    let mut state = BufferState::default();
    state.update_history(AppView::Admin);
    // Current active view is Admin, but panes have Intro from before Admin was added
    // Actually, update_history syncs to pane, so panes now have Admin

    // Replace Admin with Login
    state.replace_workspace_view(&AppView::Admin, AppView::Login);

    // EXACT: All panes should now have Login
    assert_eq!(state.panes().len(), 1);
    assert!(matches!(state.panes()[0].view, AppView::Login));
}

// =============================================================================
// sync_active_pane_to_active_buffer behavior
// =============================================================================

#[test]
fn sync_active_pane_updates_pane_view_to_active() {
    let mut state = BufferState::default();
    state.split_active_pane(PaneSplit::Horizontal);

    state.update_history(AppView::Admin);

    state.sync_active_pane_to_active_buffer();

    // EXACT: Active pane should now have Admin
    assert!(matches!(
        state.panes().get(state.active_pane_index()).unwrap().view,
        AppView::Admin
    ));
}

// =============================================================================
// EditorInstanceId for form paths
// =============================================================================

#[test]
fn editor_instance_canonical_creates_consistent_id() {
    let path = "users/profile".to_string();
    let id1 = EditorInstanceId::canonical(path.clone());
    let id2 = EditorInstanceId::canonical(path.clone());

    assert_eq!(id1, id2);
}

#[test]
fn editor_instance_for_pane_creates_different_ids() {
    let path = "users/profile".to_string();
    let pane1 = PaneId(1);
    let pane2 = PaneId(2);

    let id1 = EditorInstanceId::for_pane(path.clone(), pane1);
    let id2 = EditorInstanceId::for_pane(path.clone(), pane2);

    assert_ne!(id1, id2);
}

#[test]
fn editor_instance_id_path_matches() {
    let path = "test/path".to_string();
    let id = EditorInstanceId::canonical(path.clone());

    assert_eq!(id.path(), path);
}

#[test]
fn form_view_creates_editor_instance() {
    let mut state = BufferState::default();
    let form_path = "users/profile".to_string();

    state.update_history(AppView::Form(form_path.clone()));

    let instance = state.active_editor_instance();
    assert!(instance.is_some());
    assert_eq!(instance.unwrap().path(), form_path);
}

#[test]
fn non_form_view_has_no_editor_instance() {
    let mut state = BufferState::default();
    state.update_history(AppView::Login);

    let instance = state.active_editor_instance();

    assert!(instance.is_none());
}

#[test]
fn form_path_preserved_across_pane_operations() {
    let mut state = BufferState::default();
    let form_path = "test/table".to_string();

    state.update_history(AppView::Form(form_path.clone()));
    state.split_active_pane(PaneSplit::Horizontal);
    state.workspace.active_pane = 0;
    state.focus_next_pane();

    let instance = state.active_editor_instance();
    assert!(instance.is_some());
    assert_eq!(instance.unwrap().path(), form_path);
}

// =============================================================================
// sanitize_for_role normalization
// =============================================================================

#[test]
fn sanitize_for_role_admin_sees_admin_views() {
    let mut state = BufferState::default();
    state.update_history(AppView::Admin);
    state.update_history(AppView::NonAdmin);
    // History: [Intro, Admin, NonAdmin]

    let result = state.sanitize_for_role(Some(&UserRole::Admin));

    assert!(result);
    assert!(state.history.contains(&AppView::Admin));
    assert!(!state.history.contains(&AppView::NonAdmin));
}

#[test]
fn sanitize_for_role_data_role_sees_non_admin_views() {
    let mut state = BufferState::default();
    state.update_history(AppView::Admin);
    state.update_history(AppView::NonAdmin);
    // History: [Intro, Admin, NonAdmin]

    let result = state.sanitize_for_role(Some(&UserRole::Data("guest".to_string())));

    assert!(result);
    assert!(!state.history.contains(&AppView::Admin));
    assert!(state.history.contains(&AppView::NonAdmin));
}

#[test]
fn sanitize_for_role_unauthenticated_shows_login() {
    let mut state = BufferState::default();
    state.update_history(AppView::Admin);
    state.update_history(AppView::Form("users/profile".to_string()));
    // History: [Intro, Admin, Form]

    let result = state.sanitize_for_role(None);

    assert!(result); // State changed
    // Admin becomes Login, Form becomes Login
    assert!(state.history.contains(&AppView::Login));
    assert!(!state.history.contains(&AppView::Admin));
}

#[test]
fn sanitize_for_role_no_change_when_role_matches() {
    let mut state = BufferState::default();
    state.update_history(AppView::Admin);
    // History: [Intro, Admin]

    let result = state.sanitize_for_role(Some(&UserRole::Admin));

    assert!(!result); // No change needed
}

#[test]
fn sanitize_for_role_intro_unchanged() {
    let mut state = BufferState::default();
    // Only Intro

    let result = state.sanitize_for_role(None);

    assert!(!result); // No change
    assert!(matches!(state.get_active_view(), Some(&AppView::Intro)));
}

#[test]
fn sanitize_for_role_add_validation_set_normalizes_to_role() {
    let mut state = BufferState::default();
    state.update_history(AppView::AddValidationSet {
        profile_name: "test".to_string(),
    });

    // As admin
    let result_admin = state.sanitize_for_role(Some(&UserRole::Admin));
    assert!(!result_admin);
    assert!(state.history.contains(&AppView::AddValidationSet {
        profile_name: "test".to_string(),
    }));

    // Reset and try as a data role.
    state.update_history(AppView::Admin);
    let result_data =
        state.sanitize_for_role(Some(&UserRole::Data("guest".to_string())));
    assert!(result_data);
    assert!(state.history.contains(&AppView::NonAdmin));
}

#[test]
fn sanitize_for_role_form_preserves_path_when_authenticated() {
    let mut state = BufferState::default();
    let form_path = "users/profile".to_string();
    state.update_history(AppView::Form(form_path.clone()));

    let result = state.sanitize_for_role(Some(&UserRole::Admin));

    assert!(!result); // No change needed
    assert!(state.history.contains(&AppView::Form(form_path)));
}

// =============================================================================
// display_name_with_context behavior
// =============================================================================

#[test]
fn display_name_simple_views() {
    assert_eq!(AppView::Intro.display_name(), "Intro");
    assert_eq!(AppView::Auth.display_name(), "Auth");
    assert_eq!(AppView::Login.display_name(), "Login");
    assert_eq!(AppView::Register.display_name(), "Register");
    assert_eq!(AppView::Admin.display_name(), "Admin_Panel");
    assert_eq!(AppView::NonAdmin.display_name(), "NonAdmin_Panel");
}

#[test]
fn display_name_add_validation_views() {
    assert_eq!(
        AppView::AddValidation {
            profile_name: "test".to_string(),
            table_id: 1,
            table_name: "users".to_string(),
            target_column: "email".to_string(),
        }
        .display_name(),
        "Add_Validation"
    );
    assert_eq!(
        AppView::AddValidationSet {
            profile_name: "test".to_string()
        }
        .display_name(),
        "Add_Rules"
    );
    assert_eq!(
        AppView::AddValidationRule {
            profile_name: "test".to_string(),
            set_local: true,
            return_to_set: false,
        }
        .display_name(),
        "Add_Rule"
    );
}

#[test]
fn display_name_form() {
    assert_eq!(AppView::Form("profile".to_string()).display_name(), "Form");
    assert_eq!(
        AppView::Form("users/profile".to_string()).display_name(),
        "Form"
    );
}

#[test]
fn display_name_with_context_extracts_table_from_path() {
    // "profile/table" should extract "table"
    let view = AppView::Form("profile/table".to_string());
    assert_eq!(view.display_name_with_context(None), "table");
}

#[test]
fn display_name_with_context_single_segment_returns_fallback() {
    // "profile" has no slash, so table extraction fails
    let view = AppView::Form("profile".to_string());
    assert_eq!(
        view.display_name_with_context(None),
        "Data Form" // Default fallback
    );
}

#[test]
fn display_name_with_context_deeply_nested_uses_second_segment() {
    // "a/b/c" should extract "b"
    let view = AppView::Form("a/b/c".to_string());
    assert_eq!(view.display_name_with_context(None), "b");
}

#[test]
fn display_name_with_context_uses_provided_table_name_fallback() {
    let view = AppView::Form("profile".to_string());
    assert_eq!(
        view.display_name_with_context(Some("custom_table")),
        "custom_table"
    );
}

#[test]
fn display_name_with_context_for_non_form_view() {
    // Non-form views ignore the fallback parameter
    assert_eq!(
        AppView::Login.display_name_with_context(Some("ignored")),
        "Login"
    );
    assert_eq!(
        AppView::Admin.display_name_with_context(Some("ignored")),
        "Admin_Panel"
    );
}

#[test]
fn display_name_scratch() {
    assert_eq!(AppView::Scratch.display_name(), "*scratch*");
}

// =============================================================================
// normalize_view_for_role standalone function
// =============================================================================

#[test]
fn normalize_view_for_role_admin_to_admin() {
    let view = AppView::Admin;
    let normalized = normalize_view_for_role(&view, Some(&UserRole::Admin));
    assert!(matches!(normalized, AppView::Admin));
}

#[test]
fn normalize_view_for_role_admin_to_non_admin() {
    let view = AppView::Admin;
    let normalized =
        normalize_view_for_role(&view, Some(&UserRole::Data("guest".to_string())));
    assert!(matches!(normalized, AppView::NonAdmin));
}

#[test]
fn normalize_view_for_role_admin_to_unauthenticated() {
    let view = AppView::Admin;
    let normalized = normalize_view_for_role(&view, None);
    assert!(matches!(normalized, AppView::Login));
}

#[test]
fn normalize_view_for_role_non_admin_to_admin() {
    let view = AppView::NonAdmin;
    let normalized = normalize_view_for_role(&view, Some(&UserRole::Admin));
    assert!(matches!(normalized, AppView::Admin));
}

#[test]
fn normalize_view_for_role_form_preserves_path_authenticated() {
    let view = AppView::Form("users/profile".to_string());
    let normalized = normalize_view_for_role(&view, Some(&UserRole::Admin));
    assert!(matches!(normalized, AppView::Form(path) if path == "users/profile"));
}

#[test]
fn normalize_view_for_role_form_becomes_login_unauthenticated() {
    let view = AppView::Form("users/profile".to_string());
    let normalized = normalize_view_for_role(&view, None);
    assert!(matches!(normalized, AppView::Login));
}

#[test]
fn normalize_view_for_role_public_views_unchanged() {
    // Intro, Login, Register, Scratch should always pass through unchanged
    for view in [
        AppView::Intro,
        AppView::Login,
        AppView::Register,
        AppView::Scratch,
    ] {
        let normalized = normalize_view_for_role(&view, Some(&UserRole::Admin));
        assert_eq!(normalized, view);
        let normalized2 = normalize_view_for_role(&view, None);
        assert_eq!(normalized2, view);
    }
}

// =============================================================================
// Edge cases
// =============================================================================

#[test]
fn empty_history_get_active_view_returns_none() {
    let mut state = BufferState::default();
    state.history.clear();
    state.active_index = 0;

    let view = state.get_active_view();

    assert!(view.is_none());
}

#[test]
fn close_buffer_with_special_chars_in_path() {
    let mut state = BufferState::default();
    state.update_history(AppView::Form("table_name/field-123".to_string()));

    let result = state.close_buffer_with_intro_fallback(Some("current_table"));

    assert!(result.contains("Closed"));
}
