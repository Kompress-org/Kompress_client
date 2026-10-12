use crate::common::buffer_state;
use client::buffer::AppView;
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
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    pane_editors.navigate_to(&mut buffer, AppView::Form("profile/invoice".to_string()));

    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    assert_eq!(buffer.split_direction(), Some(PaneSplit::Vertical));
    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(buffer.active_pane_index(), 0);
    assert_eq!(journal_id(&buffer.panes()[1].view), Some(42));
    assert!(!buffer.history.iter().any(|view| view.is_preview()));
}

#[test]
fn switching_rows_replaces_only_the_automatic_preview() {
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    pane_editors.navigate_to(&mut buffer, AppView::Form("profile/invoice".to_string()));

    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));
    let first_preview_pane = buffer
        .panes()
        .iter()
        .find(|pane| journal_id(&pane.view) == Some(42))
        .map(|pane| pane.pane_id)
        .unwrap();

    request(&mut preview, 2, Some(84));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    assert_eq!(buffer.panes().len(), 2);
    assert!(
        !buffer
            .panes()
            .iter()
            .any(|pane| pane.pane_id == first_preview_pane)
    );
    assert!(
        buffer
            .panes()
            .iter()
            .any(|pane| journal_id(&pane.view) == Some(84))
    );
}

#[test]
fn manual_preview_pane_is_preserved_when_automatic_preview_changes() {
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    pane_editors.navigate_to(&mut buffer, AppView::Form("profile/invoice".to_string()));
    pane_editors.split_editor_pane(&mut buffer, PaneSplit::Horizontal);
    pane_editors.navigate_to(&mut buffer, ledger(7));
    pane_editors.previous_editor_pane(&mut buffer);

    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));
    request(&mut preview, 2, Some(84));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    assert_eq!(buffer.panes().len(), 2);
    assert!(
        buffer
            .panes()
            .iter()
            .any(|pane| journal_id(&pane.view) == Some(84))
    );

    preview.suspend();
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    assert_eq!(buffer.panes().len(), 2);
    assert!(
        buffer
            .panes()
            .iter()
            .any(|pane| journal_id(&pane.view) == Some(7))
    );
}

#[test]
fn focus_switch_restores_existing_buffer_and_focus_return_reopens_preview() {
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    pane_editors.navigate_to(&mut buffer, AppView::Form("profile/invoice".to_string()));
    pane_editors.split_editor_pane(&mut buffer, PaneSplit::Horizontal);
    pane_editors.navigate_to(&mut buffer, AppView::Scratch);
    pane_editors.previous_editor_pane(&mut buffer);

    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(journal_id(&buffer.panes()[1].view), Some(42));

    pane_editors.next_editor_pane(&mut buffer);
    preview.suspend();
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(buffer.active_pane_index(), 1);
    assert!(matches!(&buffer.panes()[1].view, AppView::Scratch));

    pane_editors.previous_editor_pane(&mut buffer);
    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(journal_id(&buffer.panes()[1].view), Some(42));
}

#[test]
fn row_without_preview_closes_the_automatic_preview() {
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    pane_editors.navigate_to(&mut buffer, AppView::Form("profile/invoice".to_string()));
    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    request(&mut preview, 2, None);
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    assert_eq!(buffer.panes().len(), 1);
    assert!(!buffer.panes().iter().any(|pane| pane.view.is_preview()));
}

#[test]
fn manually_closed_preview_stays_closed_until_the_row_changes() {
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    pane_editors.navigate_to(&mut buffer, AppView::Form("profile/invoice".to_string()));
    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));
    pane_editors.next_editor_pane(&mut buffer);
    assert!(pane_editors.close_editor_pane(&mut buffer));

    request(&mut preview, 1, Some(42));

    assert!(!preview.apply_pending(&mut buffer, &mut pane_editors));
    assert_eq!(buffer.panes().len(), 1);

    request(&mut preview, 2, Some(42));

    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));
    assert_eq!(buffer.panes().len(), 2);
}

#[test]
fn invalidating_background_resource_does_not_switch_active_preview() {
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    pane_editors.navigate_to(&mut buffer, AppView::Form("profile/invoice".to_string()));
    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));

    preview.invalidate(Some(target("profile", 84)));

    assert!(!preview.apply_pending(&mut buffer, &mut pane_editors));
    assert!(
        buffer
            .panes()
            .iter()
            .any(|pane| journal_id(&pane.view) == Some(42))
    );
}

#[test]
fn promoting_automatic_preview_makes_it_a_persistent_buffer_without_a_new_split() {
    let (mut buffer, mut pane_editors) = buffer_state(client::buffer::AppView::Intro);
    let mut preview = PreviewRuntime::default();
    pane_editors.navigate_to(&mut buffer, AppView::Form("profile/invoice".to_string()));
    let ledger = ledger(42);

    request(&mut preview, 1, Some(42));
    assert!(preview.apply_pending(&mut buffer, &mut pane_editors));
    assert_eq!(buffer.panes().len(), 2);

    assert!(preview.promote_matching(&mut buffer, &mut pane_editors, &ledger));
    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(client::buffer::active_pane_view(&buffer), Some(&ledger));
    assert!(buffer.history.iter().any(|view| view == &ledger));

    preview.suspend();
    assert!(!preview.apply_pending(&mut buffer, &mut pane_editors));
    assert_eq!(buffer.panes().len(), 2);
    assert_eq!(client::buffer::active_pane_view(&buffer), Some(&ledger));
}
