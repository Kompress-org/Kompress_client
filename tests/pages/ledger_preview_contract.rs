use client::buffer::{AppView, BufferState};
use client::pages::ledger::preview::LedgerPreviewRuntime;
use tui_pages::PaneSplit;

#[test]
fn automatic_preview_creates_vertical_sibling_without_stealing_focus() {
    let mut buffer = BufferState::default();
    let mut preview = LedgerPreviewRuntime::default();
    buffer.update_history(AppView::Form("profile/invoice".to_string()));

    preview.request_row_state("profile", "invoice", 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.split_direction(), Some(PaneSplit::Vertical));
    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(buffer.active_pane_index(), 0);
    assert!(matches!(
        &buffer.panes()[1].view,
        AppView::Ledger { profile_name, journal_id }
            if profile_name == "profile" && *journal_id == 42
    ));
    assert!(!buffer.history.iter().any(AppView::is_ledger));
}

#[test]
fn switching_rows_replaces_only_the_automatic_preview() {
    let mut buffer = BufferState::default();
    let mut preview = LedgerPreviewRuntime::default();
    buffer.update_history(AppView::Form("profile/invoice".to_string()));

    preview.request_row_state("profile", "invoice", 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));
    let first_preview_pane = buffer
        .panes()
        .iter()
        .find(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 42, .. }))
        .map(|pane| pane.pane_id)
        .unwrap();

    preview.request_row_state("profile", "invoice", 2, Some(84));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert!(!buffer.panes().iter().any(|pane| pane.pane_id == first_preview_pane));
    assert!(buffer
        .panes()
        .iter()
        .any(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 84, .. })));
}

#[test]
fn manual_ledger_pane_is_preserved_when_automatic_preview_changes() {
    let mut buffer = BufferState::default();
    let mut preview = LedgerPreviewRuntime::default();
    buffer.update_history(AppView::Form("profile/invoice".to_string()));
    buffer.split_active_pane(PaneSplit::Horizontal);
    buffer.update_history(AppView::Ledger {
        profile_name: "profile".to_string(),
        journal_id: 7,
    });
    buffer.focus_previous_pane();

    preview.request_row_state("profile", "invoice", 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));
    preview.request_row_state("profile", "invoice", 2, Some(84));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert!(buffer
        .panes()
        .iter()
        .any(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 84, .. })));

    preview.suspend();
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert!(buffer
        .panes()
        .iter()
        .any(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 7, .. })));
}

#[test]
fn focus_switch_restores_existing_buffer_and_focus_return_reopens_preview() {
    let mut buffer = BufferState::default();
    let mut preview = LedgerPreviewRuntime::default();
    buffer.update_history(AppView::Form("profile/invoice".to_string()));
    buffer.split_active_pane(PaneSplit::Horizontal);
    buffer.update_history(AppView::Scratch);
    buffer.focus_previous_pane();

    preview.request_row_state("profile", "invoice", 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert!(matches!(
        &buffer.panes()[1].view,
        AppView::Ledger { journal_id: 42, .. }
    ));

    buffer.focus_next_pane();
    preview.suspend();
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(buffer.active_pane_index(), 1);
    assert!(matches!(&buffer.panes()[1].view, AppView::Scratch));

    buffer.focus_previous_pane();
    preview.request_row_state("profile", "invoice", 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert!(matches!(
        &buffer.panes()[1].view,
        AppView::Ledger { journal_id: 42, .. }
    ));
}

#[test]
fn row_without_journal_closes_the_automatic_preview() {
    let mut buffer = BufferState::default();
    let mut preview = LedgerPreviewRuntime::default();
    buffer.update_history(AppView::Form("profile/invoice".to_string()));
    preview.request_row_state("profile", "invoice", 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    preview.request_row_state("profile", "invoice", 2, None);
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 1);
    assert!(!buffer.panes().iter().any(|pane| pane.view.is_ledger()));
}

#[test]
fn manually_closed_preview_stays_closed_until_the_row_changes() {
    let mut buffer = BufferState::default();
    let mut preview = LedgerPreviewRuntime::default();
    buffer.update_history(AppView::Form("profile/invoice".to_string()));
    preview.request_row_state("profile", "invoice", 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));
    buffer.focus_next_pane();
    assert!(buffer.close_active_pane());

    preview.request_row_state("profile", "invoice", 1, Some(42));

    assert!(!preview.apply_pending(&mut buffer));
    assert_eq!(buffer.panes().len(), 1);

    preview.request_row_state("profile", "invoice", 2, Some(42));

    assert!(preview.apply_pending(&mut buffer));
    assert_eq!(buffer.panes().len(), 2);
}

#[test]
fn invalidating_background_journal_does_not_switch_active_preview() {
    let mut buffer = BufferState::default();
    let mut preview = LedgerPreviewRuntime::default();
    buffer.update_history(AppView::Form("profile/invoice".to_string()));
    preview.request_row_state("profile", "invoice", 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    preview.invalidate_server_state("profile", Some(84));

    assert!(!preview.apply_pending(&mut buffer));
    assert!(buffer
        .panes()
        .iter()
        .any(|pane| matches!(&pane.view, AppView::Ledger { journal_id: 42, .. })));
}

#[test]
fn promoting_automatic_preview_makes_it_a_persistent_buffer_without_a_new_split() {
    let mut buffer = BufferState::default();
    let mut preview = LedgerPreviewRuntime::default();
    buffer.update_history(AppView::Form("profile/invoice".to_string()));
    let ledger = AppView::Ledger {
        profile_name: "profile".to_string(),
        journal_id: 42,
    };

    preview.request_row_state("profile", "invoice", 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));
    assert_eq!(buffer.panes().len(), 2);

    assert!(preview.promote_matching(&mut buffer, &ledger));
    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(buffer.active_pane_view(), Some(&ledger));
    assert!(buffer.history.iter().any(|view| view == &ledger));

    preview.suspend();
    assert!(!preview.apply_pending(&mut buffer));
    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(buffer.active_pane_view(), Some(&ledger));
}
