//! Contract tests for the remaining InputOrchestrator focus adapter.

use crate::common::FocusManagerTestExt;
use client::focus_manager::FocusManagerExt;
use client::focus_manager::target::FocusTarget;

#[test]
fn next_applies_to_focus_manager() {
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0), FocusTarget::Button(1)]);

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::Next);

    assert!(matches!(
        orchestrator.focus_manager.current_target(),
        Some(FocusTarget::Button(1))
    ));
}

#[test]
fn prev_applies_to_focus_manager() {
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0), FocusTarget::Button(1)]);
    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::Next);

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::Prev);

    assert!(matches!(
        orchestrator.focus_manager.current_target(),
        Some(FocusTarget::Button(0))
    ));
}

#[test]
fn set_focus_applies_to_focus_manager() {
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0), FocusTarget::Button(1)]);

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::Set(
        FocusTarget::Button(1),
    ));

    assert!(matches!(
        orchestrator.focus_manager.current_target(),
        Some(FocusTarget::Button(1))
    ));
}

#[test]
fn open_overlay_applies_to_focus_manager() {
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0)]);

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::Open(
        FocusTarget::CommandBar,
    ));

    assert!(
        orchestrator
            .focus_manager
            .is_overlay_target_open(&FocusTarget::CommandBar)
    );
}

#[test]
fn close_overlay_applies_to_focus_manager() {
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0)]);
    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::Open(
        FocusTarget::CommandBar,
    ));

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::Close(
        FocusTarget::CommandBar,
    ));

    assert!(!orchestrator.focus_manager.has_overlay());
}

#[test]
fn register_page_applies_to_focus_manager() {
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0), FocusTarget::Button(1)]);

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::RegisterPage(vec![
        FocusTarget::CanvasField(0),
    ]));

    assert!(matches!(
        orchestrator.focus_manager.current_target(),
        Some(FocusTarget::CanvasField(0))
    ));
}

#[test]
fn show_dialog_applies_to_focus_manager() {
    use client::dialog::state::DialogData;
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0)]);

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::ShowDialog(
        DialogData::new(
            "Title",
            "Msg",
            vec!["OK".to_string()],
            client::ui::handlers::context::DialogPurpose::SaveTableSuccess,
        ),
    ));

    assert!(orchestrator.focus_manager.is_dialog_visible());
}

#[test]
fn clear_overlay_clears_any_overlay() {
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0)]);
    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::Open(
        FocusTarget::CommandBar,
    ));

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::ClearOverlay);

    assert!(!orchestrator.focus_manager.has_overlay());
}

#[test]
fn exit_canvas_forward_applies_to_focus_manager() {
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::CanvasField(0), FocusTarget::Button(0)]);

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::ExitCanvasForward);

    assert!(matches!(
        orchestrator.focus_manager.current_target(),
        Some(FocusTarget::Button(0))
    ));
}

#[test]
fn exit_canvas_backward_applies_to_focus_manager() {
    let mut orchestrator = crate::common::input_orchestrator();
    orchestrator
        .focus_manager
        .register_client_page(vec![FocusTarget::Button(0), FocusTarget::CanvasField(0)]);
    orchestrator
        .focus_manager
        .set_client_focus(FocusTarget::CanvasField(0));

    orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::ExitCanvasBackward);

    assert!(matches!(
        orchestrator.focus_manager.current_target(),
        Some(FocusTarget::Button(0))
    ));
}
