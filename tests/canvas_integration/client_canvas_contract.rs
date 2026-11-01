//! Client expectations for canvas/editor behavior used by routing code.

use crate::common::{FocusManager, FocusManagerTestExt};
use client::focus_manager::{FocusManagerExt, FocusTarget};
use client::pages::add_logic::state::AddLogicPageState;
use client::pages::forms::{FieldDefinition, FormState};
use tui_pages::canvas::{AppMode, CanvasAction, FormEditor};
use tui_pages::canvas::{BoundaryExit, HostActionOutcome, execute_action_for_host};

fn field(name: &str) -> FieldDefinition {
    FieldDefinition {
        original_display_name: name.to_string(),
        display_name: name.to_string(),
        data_key: name.to_string(),
        field_type: common::field_type::FieldType::Text,
        is_link: false,
        is_computed: false,
        link_target_table: None,
    }
}

fn editor() -> FormEditor<FormState> {
    FormEditor::new(FormState::new(
        "profile".to_string(),
        "table".to_string(),
        vec![field("name"), field("email")],
    ))
}

#[test]
fn editor_starts_in_read_only_mode() {
    assert_eq!(editor().mode(), AppMode::Nor);
}

#[test]
fn enter_and_exit_edit_mode_changes_mode() {
    let mut editor = editor();

    let _ = editor.execute(CanvasAction::EnterEditMode);
    assert_eq!(editor.mode(), AppMode::Ins);

    let _ = editor.execute(CanvasAction::ExitEditMode);
    assert_eq!(editor.mode(), AppMode::Nor);
}

#[test]
fn insert_char_updates_current_field_in_edit_mode() {
    let mut editor = editor();
    let _ = editor.execute(CanvasAction::EnterEditMode);

    let _ = editor.execute(CanvasAction::InsertChar('a'));
    let _ = editor.execute(CanvasAction::InsertChar('b'));

    assert_eq!(editor.current_text(), "ab");
    assert!(editor.data_provider().has_unsaved_changes);
}

#[test]
fn delete_backward_removes_inserted_character() {
    let mut editor = editor();
    let _ = editor.execute(CanvasAction::EnterEditMode);
    let _ = editor.execute(CanvasAction::InsertChar('a'));
    let _ = editor.execute(CanvasAction::InsertChar('b'));

    let _ = editor.execute(CanvasAction::DeleteBackward);

    assert_eq!(editor.current_text(), "a");
}

#[test]
fn next_and_prev_field_change_current_field() {
    let mut editor = editor();

    let _ = editor.execute(CanvasAction::NextField);
    assert_eq!(editor.current_field(), 1);

    let _ = editor.execute(CanvasAction::PrevField);
    assert_eq!(editor.current_field(), 0);
}

#[test]
fn boundary_exit_bottom_maps_to_host_outcome() {
    let mut editor = editor();
    let _ = editor.execute(CanvasAction::NextField);

    let outcome = execute_action_for_host(&mut editor, CanvasAction::NextField);

    assert!(matches!(
        outcome,
        HostActionOutcome::ExitCanvas(BoundaryExit::Bottom)
    ));
}

#[test]
fn boundary_exit_top_maps_to_host_outcome() {
    let mut editor = editor();

    let outcome = execute_action_for_host(&mut editor, CanvasAction::PrevField);

    assert!(matches!(
        outcome,
        HostActionOutcome::ExitCanvas(BoundaryExit::Top)
    ));
}

#[test]
fn focus_manager_exits_canvas_forward_to_next_button() {
    let mut focus = FocusManager::new();
    focus.register_client_page(vec![
        FocusTarget::Component(tui_pages::ComponentId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);

    focus.exit_canvas_forward();

    assert_eq!(
        focus.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login)
        )))
    );
}

#[test]
fn focus_manager_exits_canvas_backward_to_previous_button() {
    let mut focus = FocusManager::new();
    focus.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Component(tui_pages::ComponentId(0)),
    ]);
    focus.set_client_focus(FocusTarget::Component(tui_pages::ComponentId(0)));

    focus.exit_canvas_backward();

    assert_eq!(
        focus.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login)
        )))
    );
}

#[test]
fn add_logic_preview_focus_is_section_and_script_editor_is_internal_canvas() {
    let page = AddLogicPageState::new(
        "profile".to_string(),
        1,
        "table".to_string(),
        "column".to_string(),
    );
    let targets = page.page_spec().focus_targets;

    assert!(
        targets
            .iter()
            .any(|target| matches!(target, FocusTarget::Section(_)))
    );
    let script_editor = targets
        .iter()
        .find(|target| matches!(target, FocusTarget::InternalComponent(_)))
        .expect("script editor should be an internal canvas field");
    assert!(!script_editor.is_top_level_navigable());
}
