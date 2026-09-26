// tests/interaction/routing/handler_contract.rs
//!
//! Contract tests for ActionDecider::resolve routing behavior.
//!
//! These tests freeze the current routing contract around tui-pages input
//! responses.

use client::focus_manager::FocusTarget;
use client::interaction::action::{
    KeybindAction, KeybindActionCommand, KeybindDefaults, ResolvedAction,
};
use client::interaction::routing::handler::{ActionDecider, ActionResolution, PageIdentifier};
use tui_pages::canvas::CanvasAction;

fn resolve(
    action: ResolvedAction,
    focus: FocusTarget,
    page_id: PageIdentifier,
) -> ActionResolution {
    ActionDecider::resolve(&action, &focus, &page_id)
}

#[test]
fn delete_entry_routes_to_form_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::DeleteEntry),
        FocusTarget::CanvasField(0),
        PageIdentifier::Form("profile/table".to_string()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            action: ResolvedAction::Keybind(KeybindAction::DeleteEntry),
            ..
        }
    ));
}

// =============================================================================
// Focus intents always become GlobalLogic
// =============================================================================

#[test]
fn focus_intent_always_becomes_global_logic_on_canvas_field() {
    let resolution = resolve(
        ResolvedAction::Focus(client::focus_manager::register_page(vec![
            FocusTarget::CanvasField(0),
        ])),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(
        matches!(
            resolution,
            ActionResolution::GlobalLogic(ResolvedAction::Focus(_))
        ),
        "Focus intent on CanvasField should be GlobalLogic, got {:?}",
        resolution
    );
}

#[test]
fn focus_intent_always_becomes_global_logic_on_button() {
    let resolution = resolve(
        ResolvedAction::Focus(client::focus_manager::register_page(vec![
            FocusTarget::Button(client::focus_manager::Control::Button(0)),
        ])),
        FocusTarget::Button(client::focus_manager::Control::Button(0)),
        PageIdentifier::Admin,
    );

    assert!(
        matches!(
            resolution,
            ActionResolution::GlobalLogic(ResolvedAction::Focus(_))
        ),
        "Focus intent on Button should be GlobalLogic, got {:?}",
        resolution
    );
}

#[test]
fn focus_intent_always_becomes_global_logic_on_sidebar() {
    let resolution = resolve(
        ResolvedAction::Focus(client::focus_manager::register_page(vec![
            FocusTarget::Overlay(client::focus_manager::Control::Sidebar),
        ])),
        FocusTarget::Overlay(client::focus_manager::Control::Sidebar),
        PageIdentifier::Admin,
    );

    assert!(
        matches!(
            resolution,
            ActionResolution::GlobalLogic(ResolvedAction::Focus(_))
        ),
        "Focus intent on Sidebar should be GlobalLogic, got {:?}",
        resolution
    );
}

// =============================================================================
// Navigation on canvas becomes CanvasLogic
// =============================================================================

#[test]
fn up_on_canvas_field_becomes_canvas_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Up)),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::MoveUp)
        }
    ));
}

#[test]
fn down_on_canvas_field_becomes_canvas_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Down)),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::MoveDown)
        }
    ));
}

#[test]
fn left_on_canvas_field_becomes_canvas_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Left)),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::MoveLeft)
        }
    ));
}

#[test]
fn right_on_canvas_field_becomes_canvas_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Right)),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::MoveRight)
        }
    ));
}

#[test]
fn next_on_canvas_field_becomes_canvas_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Next)),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::NextField)
        }
    ));
}

#[test]
fn prev_on_canvas_field_becomes_canvas_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Prev)),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::PrevField)
        }
    ));
}

#[test]
fn escape_on_canvas_field_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
        FocusTarget::CanvasField(0),
        PageIdentifier::AddValidationRule,
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::AddValidationRule,
            action: ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)
        }
    ));
}

#[test]
fn up_on_internal_canvas_field_becomes_canvas_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Up)),
        FocusTarget::InternalCanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::MoveUp)
        }
    ));
}

// =============================================================================
// Navigation outside canvas does NOT become CanvasLogic
// =============================================================================

#[test]
fn up_on_button_is_global_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Up)),
        FocusTarget::Button(client::focus_manager::Control::Button(0)),
        PageIdentifier::Admin,
    );

    assert!(matches!(resolution, ActionResolution::GlobalLogic(_)));
}

#[test]
fn navigation_on_sidebar_is_global_logic() {
    for nav in [
        KeybindDefaults::Up,
        KeybindDefaults::Down,
        KeybindDefaults::Left,
        KeybindDefaults::Right,
    ] {
        let resolution = resolve(
            ResolvedAction::Keybind(KeybindAction::Navigation(nav.clone())),
            FocusTarget::Overlay(client::focus_manager::Control::Sidebar),
            PageIdentifier::Admin,
        );

        assert!(
            !matches!(resolution, ActionResolution::CanvasLogic { .. }),
            "Navigation {:?} on Sidebar should NOT be CanvasLogic, got {:?}",
            nav,
            resolution
        );
        assert!(matches!(resolution, ActionResolution::GlobalLogic(_)));
    }
}

#[test]
fn navigation_on_command_bar_is_global_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Up)),
        FocusTarget::Overlay(client::focus_manager::Control::CommandBar),
        PageIdentifier::Admin,
    );

    assert!(!matches!(resolution, ActionResolution::CanvasLogic { .. }));
    assert!(matches!(resolution, ActionResolution::GlobalLogic(_)));
}

#[test]
fn navigation_on_picker_is_global_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Up)),
        FocusTarget::Overlay(client::focus_manager::Control::Picker),
        PageIdentifier::Admin,
    );

    assert!(!matches!(resolution, ActionResolution::CanvasLogic { .. }));
    assert!(matches!(resolution, ActionResolution::GlobalLogic(_)));
}

#[test]
fn navigation_on_dialog_button_is_global_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Up)),
        FocusTarget::ModalItem(0),
        PageIdentifier::Admin,
    );

    assert!(!matches!(resolution, ActionResolution::CanvasLogic { .. }));
    assert!(matches!(resolution, ActionResolution::GlobalLogic(_)));
}

// =============================================================================
// Picker actions become PageLogic
// =============================================================================

#[test]
fn picker_toggle_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::PickerToggle,
        )),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::Admin,
            ..
        }
    ));
}

#[test]
fn filter_becomes_page_logic() {
    let action = ResolvedAction::Keybind(KeybindAction::CommandLine(
        KeybindActionCommand::FormFilter,
    ));
    let resolution = resolve(
        action.clone(),
        FocusTarget::CanvasField(0),
        PageIdentifier::Form("profile/table".to_string()),
    );
    assert!(matches!(
        resolution,
        ActionResolution::PageLogic { action: routed, .. } if routed == action
    ));
}

#[test]
fn picker_toggle_current_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::PickerToggleCurrent,
        )),
        FocusTarget::CanvasField(0),
        PageIdentifier::AddValidationSet,
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::AddValidationSet,
            ..
        }
    ));
}

#[test]
fn enter_command_mode_on_picker_is_unresolved() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::EnterCommandMode,
        )),
        FocusTarget::Overlay(client::focus_manager::Control::Picker),
        PageIdentifier::Admin,
    );

    assert!(matches!(resolution, ActionResolution::Unresolved));
}

#[test]
fn enter_command_mode_on_find_file_palette_is_unresolved() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::EnterCommandMode,
        )),
        FocusTarget::Overlay(client::focus_manager::Control::FindFilePalette),
        PageIdentifier::Admin,
    );

    assert!(matches!(resolution, ActionResolution::Unresolved));
}

#[test]
fn enter_command_mode_on_search_palette_is_unresolved() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::EnterCommandMode,
        )),
        FocusTarget::Overlay(client::focus_manager::Control::SearchPalette),
        PageIdentifier::Admin,
    );

    assert!(matches!(resolution, ActionResolution::Unresolved));
}

// =============================================================================
// Select on various targets
// =============================================================================

#[test]
fn select_on_button_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        FocusTarget::Button(client::focus_manager::Control::Button(0)),
        PageIdentifier::Admin,
    );

    assert!(matches!(resolution, ActionResolution::PageLogic { .. }));
}

#[test]
fn select_on_canvas_field_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        FocusTarget::CanvasField(0),
        PageIdentifier::Form("test/form".to_string()),
    );

    assert!(matches!(resolution, ActionResolution::PageLogic { .. }));
}

#[test]
fn select_on_internal_canvas_field_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        FocusTarget::InternalCanvasField(0),
        PageIdentifier::AddValidation,
    );

    assert!(matches!(resolution, ActionResolution::PageLogic { .. }));
}

#[test]
fn select_on_section_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        FocusTarget::Section(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(resolution, ActionResolution::PageLogic { .. }));
}

#[test]
fn select_on_section_item_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        FocusTarget::SectionItem {
            section: 0,
            item: 0,
        },
        PageIdentifier::Admin,
    );

    assert!(matches!(resolution, ActionResolution::PageLogic { .. }));
}

#[test]
fn select_on_dialog_button_becomes_global_logic() {
    let resolution = resolve(
        ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        FocusTarget::ModalItem(0),
        PageIdentifier::AddValidation,
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Intent(
            tui_pages::InteractionIntent::Select
        ))
    ));
}

// =============================================================================
// Global actions: ToggleSidebar, ToggleBufferList, ForceQuit
// =============================================================================

#[test]
fn toggle_sidebar_becomes_global_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::ToggleSidebar),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::ToggleSidebar))
    ));
}

#[test]
fn toggle_buffer_list_becomes_global_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::ToggleBufferList),
        FocusTarget::Button(client::focus_manager::Control::Button(0)),
        PageIdentifier::AddValidationSet,
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::ToggleBufferList))
    ));
}

#[test]
fn force_quit_becomes_global_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::ForceQuit),
        FocusTarget::Overlay(client::focus_manager::Control::Sidebar),
        PageIdentifier::Intro,
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::ForceQuit))
    ));
}

// =============================================================================
// Save/Revert actions become PageLogic
// =============================================================================

#[test]
fn save_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Save),
        FocusTarget::CanvasField(0),
        PageIdentifier::AddValidation,
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::AddValidation,
            action: ResolvedAction::Keybind(KeybindAction::Save)
        }
    ));
}

#[test]
fn save_and_next_entry_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::SaveAndNextEntry),
        FocusTarget::CanvasField(0),
        PageIdentifier::Form("profile/table".to_string()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::Form(_),
            action: ResolvedAction::Keybind(KeybindAction::SaveAndNextEntry)
        }
    ));
}

#[test]
fn save_and_quit_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::SaveAndQuit),
        FocusTarget::Button(client::focus_manager::Control::Button(0)),
        PageIdentifier::Form("test/form".to_string()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::Form(_),
            action: ResolvedAction::Keybind(KeybindAction::SaveAndQuit)
        }
    ));
}

#[test]
fn revert_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Revert),
        FocusTarget::Overlay(client::focus_manager::Control::Sidebar),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::Admin,
            action: ResolvedAction::Keybind(KeybindAction::Revert)
        }
    ));
}

#[test]
fn revert_and_previous_entry_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::RevertAndPreviousEntry),
        FocusTarget::CanvasField(0),
        PageIdentifier::Form("profile/table".to_string()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::Form(_),
            action: ResolvedAction::Keybind(KeybindAction::RevertAndPreviousEntry)
        }
    ));
}

// =============================================================================
// PreviousEntry/NextEntry routing based on page type
// =============================================================================

#[test]
fn previous_entry_on_form_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::PreviousEntry),
        FocusTarget::CanvasField(0),
        PageIdentifier::Form("profile/table".to_string()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::Form(_),
            action: ResolvedAction::Keybind(KeybindAction::PreviousEntry)
        }
    ));
}

#[test]
fn next_entry_on_form_becomes_page_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::NextEntry),
        FocusTarget::CanvasField(0),
        PageIdentifier::Form("profile/table".to_string()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::PageLogic {
            page_id: PageIdentifier::Form(_),
            action: ResolvedAction::Keybind(KeybindAction::NextEntry)
        }
    ));
}

#[test]
fn previous_entry_on_admin_becomes_global_logic() {
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::PreviousEntry),
        FocusTarget::Overlay(client::focus_manager::Control::Sidebar),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::PreviousEntry))
    ));
}

#[test]
fn next_entry_on_non_form_page_becomes_global_logic() {
    // Test on various non-Form pages
    for page_id in [
        PageIdentifier::Admin,
        PageIdentifier::NonAdmin,
        PageIdentifier::AddValidation,
        PageIdentifier::AddValidationSet,
    ] {
        let resolution = resolve(
            ResolvedAction::Keybind(KeybindAction::NextEntry),
            FocusTarget::Button(client::focus_manager::Control::Button(0)),
            page_id,
        );

        assert!(matches!(
            resolution,
            ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::NextEntry))
        ));
    }
}

// =============================================================================
// Canvas actions routing based on focus
// =============================================================================

#[test]
fn canvas_action_on_canvas_field_becomes_canvas_logic() {
    let resolution = resolve(
        ResolvedAction::Canvas(CanvasAction::InsertChar('a')),
        FocusTarget::CanvasField(0),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::InsertChar('a'))
        }
    ));
}

#[test]
fn canvas_action_on_internal_canvas_field_becomes_canvas_logic() {
    let resolution = resolve(
        ResolvedAction::Canvas(CanvasAction::DeleteBackward),
        FocusTarget::InternalCanvasField(0),
        PageIdentifier::AddValidation,
    );

    assert!(matches!(
        resolution,
        ActionResolution::CanvasLogic {
            action: ResolvedAction::Canvas(CanvasAction::DeleteBackward)
        }
    ));
}

#[test]
fn canvas_action_on_button_becomes_global_logic() {
    let resolution = resolve(
        ResolvedAction::Canvas(CanvasAction::InsertChar('x')),
        FocusTarget::Button(client::focus_manager::Control::Button(0)),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Canvas(CanvasAction::InsertChar('x')))
    ));
}

#[test]
fn canvas_action_on_sidebar_becomes_global_logic() {
    let resolution = resolve(
        ResolvedAction::Canvas(CanvasAction::MoveDown),
        FocusTarget::Overlay(client::focus_manager::Control::Sidebar),
        PageIdentifier::Admin,
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Canvas(CanvasAction::MoveDown))
    ));
}

#[test]
fn canvas_action_on_picker_becomes_global_logic() {
    let resolution = resolve(
        ResolvedAction::Canvas(CanvasAction::NextField),
        FocusTarget::Overlay(client::focus_manager::Control::Picker),
        PageIdentifier::Form("test".to_string()),
    );

    assert!(matches!(
        resolution,
        ActionResolution::GlobalLogic(ResolvedAction::Canvas(CanvasAction::NextField))
    ));
}

// =============================================================================
// PageIdentifier form path preservation
// =============================================================================

#[test]
fn page_logic_preserves_form_path() {
    let path = "users/profile/contact_info".to_string();
    let resolution = resolve(
        ResolvedAction::Keybind(KeybindAction::Save),
        FocusTarget::CanvasField(0),
        PageIdentifier::Form(path.clone()),
    );

    match resolution {
        ActionResolution::PageLogic {
            page_id: PageIdentifier::Form(p),
            action: ResolvedAction::Keybind(KeybindAction::Save),
        } => {
            assert_eq!(p, path);
        }
        _ => panic!("Expected PageLogic with Form path, got {:?}", resolution),
    }
}
