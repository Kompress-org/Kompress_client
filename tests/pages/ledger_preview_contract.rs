use client::buffer::BufferNavigation;
use client::buffer::{AppView, BufferState};
use client::pages::ledger::preview::{LEDGER_PREVIEW_KIND, target};
use client::pages::preview::{PreviewRuntime, PreviewSource};
use tui_pages::PaneSplit;

fn ledger(journal_id: i64) -> AppView {
    AppView::Preview {
        target: target("profile", journal_id),
    }
}

fn journal_id(view: &AppView) -> Option<i64> {
    let AppView::Preview { target } = view else {
        return None;
    };
    (target.kind == LEDGER_PREVIEW_KIND)
        .then(|| target.resource_id.parse().ok())
        .flatten()
}

fn request(preview: &mut PreviewRuntime, row_id: i64, journal_id: Option<i64>) {
    preview.request_row_target(
        PreviewSource {
            profile_name: "profile".to_string(),
            table_name: "invoice".to_string(),
            row_id,
        },
        journal_id.map(|journal_id| target("profile", journal_id)),
    );
}

#[test]
fn automatic_preview_creates_vertical_sibling_without_stealing_focus() {
    let mut buffer = BufferState::with_initial_view(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    buffer.navigate_to(AppView::Form("profile/invoice".to_string()));

    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.split_direction(), Some(PaneSplit::Vertical));
    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(buffer.active_pane_index(), 0);
    assert_eq!(journal_id(&buffer.panes()[1].view), Some(42));
    assert!(!buffer.history.iter().any(|view| view.is_preview()));
}

#[test]
fn switching_rows_replaces_only_the_automatic_preview() {
    let mut buffer = BufferState::with_initial_view(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    buffer.navigate_to(AppView::Form("profile/invoice".to_string()));

    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));
    let first_preview_pane = buffer
        .panes()
        .iter()
        .find(|pane| journal_id(&pane.view) == Some(42))
        .map(|pane| pane.pane_id)
        .unwrap();

    request(&mut preview, 2, Some(84));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert!(!buffer.panes().iter().any(|pane| pane.pane_id == first_preview_pane));
    assert!(buffer
        .panes()
        .iter()
        .any(|pane| journal_id(&pane.view) == Some(84)));
}

#[test]
fn manual_preview_pane_is_preserved_when_automatic_preview_changes() {
    let mut buffer = BufferState::with_initial_view(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    buffer.navigate_to(AppView::Form("profile/invoice".to_string()));
    buffer.split_editor_pane(PaneSplit::Horizontal);
    buffer.navigate_to(ledger(7));
    buffer.previous_editor_pane();

    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));
    request(&mut preview, 2, Some(84));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert!(buffer
        .panes()
        .iter()
        .any(|pane| journal_id(&pane.view) == Some(84)));

    preview.suspend();
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert!(buffer
        .panes()
        .iter()
        .any(|pane| journal_id(&pane.view) == Some(7)));
}

#[test]
fn focus_switch_restores_existing_buffer_and_focus_return_reopens_preview() {
    let mut buffer = BufferState::with_initial_view(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    buffer.navigate_to(AppView::Form("profile/invoice".to_string()));
    buffer.split_editor_pane(PaneSplit::Horizontal);
    buffer.navigate_to(AppView::Scratch);
    buffer.previous_editor_pane();

    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(journal_id(&buffer.panes()[1].view), Some(42));

    buffer.next_editor_pane();
    preview.suspend();
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(buffer.active_pane_index(), 1);
    assert!(matches!(&buffer.panes()[1].view.target, AppView::Scratch));

    buffer.previous_editor_pane();
    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(journal_id(&buffer.panes()[1].view), Some(42));
}

#[test]
fn row_without_preview_closes_the_automatic_preview() {
    let mut buffer = BufferState::with_initial_view(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    buffer.navigate_to(AppView::Form("profile/invoice".to_string()));
    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    request(&mut preview, 2, None);
    assert!(preview.apply_pending(&mut buffer));

    assert_eq!(buffer.panes().len(), 1);
    assert!(!buffer.panes().iter().any(|pane| pane.view.is_preview()));
}

#[test]
fn manually_closed_preview_stays_closed_until_the_row_changes() {
    let mut buffer = BufferState::with_initial_view(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    buffer.navigate_to(AppView::Form("profile/invoice".to_string()));
    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));
    buffer.next_editor_pane();
    assert!(buffer.close_editor_pane());

    request(&mut preview, 1, Some(42));

    assert!(!preview.apply_pending(&mut buffer));
    assert_eq!(buffer.panes().len(), 1);

    request(&mut preview, 2, Some(42));

    assert!(preview.apply_pending(&mut buffer));
    assert_eq!(buffer.panes().len(), 2);
}

#[test]
fn invalidating_background_resource_does_not_switch_active_preview() {
    let mut buffer = BufferState::with_initial_view(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    buffer.navigate_to(AppView::Form("profile/invoice".to_string()));
    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer));

    preview.invalidate(Some(target("profile", 84)));

    assert!(!preview.apply_pending(&mut buffer));
    assert!(buffer
        .panes()
        .iter()
        .any(|pane| journal_id(&pane.view) == Some(42)));
}

#[test]
fn promoting_automatic_preview_makes_it_a_persistent_buffer_without_a_new_split() {
    let mut buffer = BufferState::with_initial_view(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    buffer.navigate_to(AppView::Form("profile/invoice".to_string()));
    let ledger = ledger(42);

    request(&mut preview, 1, Some(42));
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
