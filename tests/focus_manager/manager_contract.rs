// tests/focus_manager/manager_contract.rs
//!
//! Contract tests for FocusManager behavior.
//!
//! These tests freeze the focus manager semantics while the implementation is
//! backed by tui-pages.
//!
//! Test cases:
//! - register_page resets index and clears entered section, but does not clear overlays
//! - next/prev do not wrap for normal page targets
//! - InternalCanvasField is skipped by top-level navigation
//! - focus does not move while current target is canvas
//! - focus_canvas skips internal canvas fields
//! - focus_buttons focuses first button
//! - EnterSection, section next/prev clamps, LeaveSection
//! - Set(SectionItem) enters section identity correctly
//! - simple overlays take priority over page focus
//! - toggle_overlay, close_overlay only closes matching overlay
//! - dialog focus maps to DialogButton(index)
//! - dialog next/prev clamps, no wrap
//! - page focus attempts cannot steal focus from dialog
//! - picker overlay maps to FocusTarget::Overlay(client::focus_manager::Control::Picker)
//! - exit_canvas_forward/backward behavior

use crate::common::{FocusManager, FocusManagerTestExt};
use client::dialog::state::DialogData;
use client::focus_manager::FocusManagerExt;
use client::focus_manager::target::FocusTarget;
use client::picker::{PickerData, PickerEntry};
use client::ui::handlers::context::DialogPurpose;

// =============================================================================
// register_page behavior
// =============================================================================

#[test]
fn register_page_resets_index() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);
    fm.next_client(); // Move to Button(1)

    // Register new page
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(
                client::pages::login::LoginButton::Connections,
            ),
        )),
    ]);

    // Index should be reset to 0
    assert_eq!(fm.client_index(), 0);
}

#[test]
fn register_page_clears_entered_section() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);
    fm.enter_section(3); // Enter section with 3 items

    // Register new page
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);

    // Should no longer be inside section
    assert!(!fm.is_inside_section());
}

#[test]
fn register_page_does_not_clear_dialog_overlay() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_dialog(DialogData::new(
        "Confirm",
        "Are you sure?",
        vec!["Yes".to_string(), "No".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));

    // Register new page while dialog is open
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);

    // Dialog should still be open
    assert!(fm.is_dialog_visible());
}

#[test]
fn register_page_does_not_clear_any_overlay() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::CommandBar,
    ));

    // Register new page
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);

    // Simple overlay should also be preserved (like dialog)
    // Comment says: "Don't clear overlay - dialog might still be open"
    assert!(fm.has_overlay());
    assert!(fm.is_overlay_target_open(&FocusTarget::Overlay(
        client::focus_manager::Control::CommandBar
    )));
}

// =============================================================================
// next/prev navigation - no wrapping
// =============================================================================

#[test]
fn next_does_not_wrap_on_buttons() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(
                client::pages::login::LoginButton::Connections,
            ),
        )),
    ]);

    fm.next_client();
    assert_eq!(fm.client_index(), 1);

    fm.next_client();
    assert_eq!(fm.client_index(), 2);

    fm.next_client(); // Try to go past end
    assert_eq!(fm.client_index(), 2); // Should stay at last
}

#[test]
fn prev_does_not_wrap_on_buttons() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(
                client::pages::login::LoginButton::Connections,
            ),
        )),
    ]);
    fm.next_client();
    fm.next_client(); // Now at index 2

    fm.prev_client();
    assert_eq!(fm.client_index(), 1);

    fm.prev_client();
    assert_eq!(fm.client_index(), 0);

    fm.prev_client(); // Try to go before start
    assert_eq!(fm.client_index(), 0); // Should stay at first
}

#[test]
fn next_skips_internal_canvas_field() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::InternalComponent(tui_pages::ComponentId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);

    fm.next_client(); // Should skip InternalComponent and go to Button(1)
    assert_eq!(fm.client_index(), 2);
}

#[test]
fn prev_skips_internal_canvas_field() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::InternalComponent(tui_pages::ComponentId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);
    fm.next_client();
    fm.next_client(); // At index 2

    fm.prev_client(); // Should skip InternalComponent and go to Button(0)
    assert_eq!(fm.client_index(), 0);
}

// =============================================================================
// focus does not move while current target is canvas
// =============================================================================

#[test]
fn next_does_not_move_when_on_canvas() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Component(tui_pages::ComponentId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);
    // Index 0 is CanvasField

    fm.next_client();

    // Should stay on canvas (canvas handles its own movement)
    assert_eq!(fm.client_index(), 0);
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    ));
}

#[test]
fn prev_does_not_move_when_on_canvas() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Component(tui_pages::ComponentId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);
    // Manually set to canvas
    fm.set_client_focus(FocusTarget::Component(tui_pages::ComponentId(0)));

    fm.prev_client();

    // Should stay on canvas
    assert_eq!(fm.client_index(), 1);
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    ));
}

// =============================================================================
// focus_canvas skips internal canvas fields
// =============================================================================

#[test]
fn focus_canvas_skips_internal_fields() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::InternalComponent(tui_pages::ComponentId(0)),
        FocusTarget::Component(tui_pages::ComponentId(1)),
    ]);

    fm.focus_canvas();

    // Should go to CanvasField(1), not InternalCanvasField(0)
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(1)))
    ));
}

#[test]
fn focus_canvas_does_nothing_without_canvas() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);

    fm.focus_canvas();

    // Should stay at Button(0)
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login)
        )))
    ));
}

#[test]
fn focus_canvas_finds_only_top_level_canvas() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::InternalComponent(tui_pages::ComponentId(0)),
        FocusTarget::Component(tui_pages::ComponentId(0)),
    ]);

    fm.focus_canvas();

    // Should skip InternalCanvasField and go to CanvasField(0)
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    ));
}

// =============================================================================
// focus_buttons focuses first button
// =============================================================================

#[test]
fn focus_buttons_finds_first_button() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Component(tui_pages::ComponentId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);

    fm.focus_buttons();

    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login)
        )))
    ));
}

#[test]
fn focus_buttons_does_nothing_without_buttons() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Component(tui_pages::ComponentId(0)),
        FocusTarget::Overlay(client::focus_manager::Control::Sidebar),
    ]);

    fm.focus_buttons();

    // Should stay where it was
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    ));
}

// =============================================================================
// Section management - enter_section, next/prev within section, leave_section
// =============================================================================

#[test]
fn enter_section_creates_section_context() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);

    fm.enter_section(3); // Section has 3 items

    assert!(fm.is_inside_section());
    let (section_id, item_index) = fm.current_section().unwrap();
    assert_eq!(section_id, tui_pages::SectionId(0));
    assert_eq!(item_index, 0);
}

#[test]
fn enter_section_with_zero_items_does_nothing() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);

    fm.enter_section(0);

    assert!(!fm.is_inside_section());
}

#[test]
fn activate_enters_registered_section() {
    let mut fm = FocusManager::new();
    let button = client::pages::login::LoginButton::Login;
    let spec = client::focus_manager::ClientPageSpec::new()
        .section(tui_pages::SectionId(0), 3)
        .button(
            button.into(),
            client::interaction::action::ResolvedAction::Activate(button.into()),
        );
    fm.apply_client_focus_intent(client::focus_manager::register_page(spec));

    fm.apply_client_focus_intent(client::focus_manager::FocusIntent::Activate);

    assert!(fm.is_inside_section());
    let (section_id, item_index) = fm.current_section().unwrap();
    assert_eq!(section_id, tui_pages::SectionId(0));
    assert_eq!(item_index, 0);
}

#[test]
fn section_next_clamps_at_last_item() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);
    fm.enter_section(3); // 3 items: 0, 1, 2

    fm.next_client(); // Should go from 0 to 1
    assert_eq!(fm.current_section().unwrap().1, 1);

    fm.next_client(); // Should go from 1 to 2
    assert_eq!(fm.current_section().unwrap().1, 2);

    fm.next_client(); // Should stay on the last item
    assert!(fm.is_inside_section());
    assert_eq!(fm.current_section().unwrap().1, 2);
}

#[test]
fn section_prev_clamps_at_first_item() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);
    fm.enter_section_at(tui_pages::SectionId(0), 3, 2); // Start at item 2

    fm.prev_client(); // Should go from 2 to 1
    assert_eq!(fm.current_section().unwrap().1, 1);

    fm.prev_client(); // Should go from 1 to 0
    assert_eq!(fm.current_section().unwrap().1, 0);

    fm.prev_client(); // Should stay on the first item
    assert!(fm.is_inside_section());
    assert_eq!(fm.current_section().unwrap().1, 0);
}

#[test]
fn leave_section_clears_section_context() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);
    fm.enter_section(3);

    fm.leave_section();

    assert!(!fm.is_inside_section());
}

// =============================================================================
// Set(SectionItem) enters section identity correctly
// =============================================================================

#[test]
fn set_section_item_creates_section_context() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);

    fm.set_section_items(vec![(tui_pages::SectionId(0), 2)]);
    fm.set_client_focus(FocusTarget::SectionItem {
        section: tui_pages::SectionId(0),
        item: 1,
    });

    // Should be inside section with the specified item
    assert!(fm.is_inside_section());
    let (section_id, item_index) = fm.current_section().unwrap();
    assert_eq!(section_id, tui_pages::SectionId(0));
    assert_eq!(item_index, 1);
}

// =============================================================================
// Simple overlays take priority over page focus
// =============================================================================

#[test]
fn simple_overlay_takes_priority_over_page() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);
    fm.next_client(); // Focus Button(1)

    fm.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::CommandBar,
    ));

    // Should report CommandBar focus, not Button(1)
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Overlay(
            client::focus_manager::Control::CommandBar
        ))
    ));
}

#[test]
fn overlay_priority_order_dialog_over_simple() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::Sidebar,
    ));
    fm.show_dialog(DialogData::new(
        "Title",
        "Message",
        vec!["OK".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));

    // Dialog takes priority
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::ModalItem(0))
    ));
}

#[test]
fn overlay_priority_order_picker_over_simple() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::Sidebar,
    ));
    fm.show_picker(PickerData::with_entries(vec![PickerEntry::new(
        "Item 1",
        vec![],
    )]));

    // Picker takes priority
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Overlay(client::focus_manager::Control::Picker))
    ));
}

// =============================================================================
// toggle_overlay and close_overlay behavior
// =============================================================================

#[test]
fn toggle_overlay_opens_when_closed() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);

    fm.toggle_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::CommandBar,
    ));

    assert!(fm.is_overlay_target_open(&FocusTarget::Overlay(
        client::focus_manager::Control::CommandBar
    )));
}

#[test]
fn toggle_overlay_closes_when_open() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::CommandBar,
    ));

    fm.toggle_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::CommandBar,
    ));

    assert!(!fm.has_overlay());
}

#[test]
fn close_overlay_only_closes_matching() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::Sidebar,
    ));

    // Try to close CommandBar (but Sidebar is open)
    fm.close_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::CommandBar,
    ));

    // Sidebar should still be open
    assert!(fm.is_overlay_target_open(&FocusTarget::Overlay(
        client::focus_manager::Control::Sidebar
    )));
}

#[test]
fn close_overlay_closes_correct_overlay() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::Sidebar,
    ));

    fm.close_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::Sidebar,
    ));

    assert!(!fm.has_overlay());
}

#[test]
fn close_overlay_does_nothing_for_non_overlay_target() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::Sidebar,
    ));

    // Try to close a button target (not an overlay)
    fm.close_client_overlay(FocusTarget::Button(client::focus_manager::Control::Button(
        client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
    )));

    // Sidebar should still be open
    assert!(fm.has_overlay());
}

// =============================================================================
// Dialog behavior
// =============================================================================

#[test]
fn dialog_focus_maps_to_dialog_button() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_dialog(DialogData::new(
        "Confirm",
        "Continue?",
        vec!["Yes".to_string(), "No".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));

    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::ModalItem(0))
    ));
}

#[test]
fn dialog_next_clamps_no_wrap() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_dialog(DialogData::new(
        "Confirm",
        "Continue?",
        vec!["Yes".to_string(), "No".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));

    fm.next_client(); // Go to button 1
    assert_eq!(fm.get_dialog_index(), Some(1));

    fm.next_client(); // Try to go past end
    assert_eq!(fm.get_dialog_index(), Some(1)); // Should stay
}

#[test]
fn dialog_prev_clamps_no_wrap() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_dialog(DialogData::new(
        "Confirm",
        "Continue?",
        vec!["Yes".to_string(), "No".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));
    fm.next_client(); // Go to button 1

    fm.prev_client(); // Go back to button 0
    assert_eq!(fm.get_dialog_index(), Some(0));

    fm.prev_client(); // Try to go before start
    assert_eq!(fm.get_dialog_index(), Some(0)); // Should stay
}

// =============================================================================
// Page focus attempts cannot steal focus from dialog
// =============================================================================

#[test]
fn set_focus_page_target_clears_dialog() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);
    fm.show_dialog(DialogData::new(
        "Confirm",
        "Continue?",
        vec!["Yes".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));

    fm.set_client_focus(FocusTarget::Button(client::focus_manager::Control::Button(
        client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
    )));

    assert_eq!(
        fm.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return)
        )))
    );
    assert!(!fm.is_dialog_visible());
}

#[test]
fn set_focus_section_clears_dialog() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);
    fm.show_dialog(DialogData::new(
        "Confirm",
        "Continue?",
        vec!["Yes".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));

    fm.set_client_focus(FocusTarget::Section(tui_pages::SectionId(0)));

    assert_eq!(
        fm.current_target(),
        Some(FocusTarget::Section(tui_pages::SectionId(0)))
    );
    assert!(!fm.is_dialog_visible());
}

#[test]
fn set_focus_section_item_clears_dialog() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);
    fm.show_dialog(DialogData::new(
        "Confirm",
        "Continue?",
        vec!["Yes".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));

    fm.set_section_items(vec![(tui_pages::SectionId(0), 1)]);
    fm.set_client_focus(FocusTarget::SectionItem {
        section: tui_pages::SectionId(0),
        item: 0,
    });

    assert_eq!(
        fm.current_target(),
        Some(FocusTarget::SectionItem {
            section: tui_pages::SectionId(0),
            item: 0,
        })
    );
    assert!(!fm.is_dialog_visible());
}

#[test]
fn dialog_button_focus_allowed() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_dialog(DialogData::new(
        "Confirm",
        "Continue?",
        vec!["Yes".to_string(), "No".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));
    fm.next_client(); // At button 1

    fm.set_client_focus(FocusTarget::ModalItem(0));

    // Should move to dialog button 0
    assert_eq!(fm.get_dialog_index(), Some(0));
}

// =============================================================================
// Picker overlay behavior
// =============================================================================

#[test]
fn picker_overlay_maps_to_picker_target() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_picker(PickerData::with_entries(vec![
        PickerEntry::new("Item 1", vec![]),
        PickerEntry::new("Item 2", vec![]),
    ]));

    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Overlay(client::focus_manager::Control::Picker))
    ));
}

#[test]
fn picker_next_moves_picker_selection() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_picker(PickerData::with_entries(vec![
        PickerEntry::new("Item 1", vec![]),
        PickerEntry::new("Item 2", vec![]),
    ]));

    // Initial state - should be at index 0
    let picker_before = fm.with_picker(Clone::clone).unwrap();
    let index_before = picker_before.rows.selected_visible_index();

    fm.next_client(); // Should move picker selection down

    let picker_data = fm.with_picker(Clone::clone).unwrap();
    // Index should have incremented (or moved to next item)
    // The exact behavior depends on picker implementation
    assert_ne!(picker_data.rows.selected_visible_index(), index_before);
}

#[test]
fn picker_prev_moves_picker_selection() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_picker(PickerData::with_entries(vec![
        PickerEntry::new("Item 1", vec![]),
        PickerEntry::new("Item 2", vec![]),
    ]));
    // Move to second item first
    fm.next_client();

    fm.prev_client(); // Should move picker selection up

    let picker_data = fm.with_picker(Clone::clone).unwrap();
    assert_eq!(picker_data.rows.selected_visible_index(), Some(0));
}

// =============================================================================
// exit_canvas_forward/backward behavior
// =============================================================================

#[test]
fn exit_canvas_forward_moves_to_next_button() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Component(tui_pages::ComponentId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);

    fm.exit_canvas_forward();

    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login)
        )))
    ));
}

#[test]
fn exit_canvas_forward_stays_when_no_button_after() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Component(tui_pages::ComponentId(0)),
    ]);

    fm.exit_canvas_forward();

    // Should not move (no navigable target after canvas)
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login)
        )))
    ));
}

#[test]
fn exit_canvas_backward_moves_to_previous_button() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
        FocusTarget::Component(tui_pages::ComponentId(0)),
    ]);

    // First focus on canvas
    fm.set_client_focus(FocusTarget::Component(tui_pages::ComponentId(0)));
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    ));

    fm.exit_canvas_backward();

    // Should move to previous non-canvas navigable target (Button(1))
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return)
        )))
    ));
}

#[test]
fn exit_canvas_backward_stays_when_no_button_before() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Component(tui_pages::ComponentId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);

    fm.exit_canvas_backward();

    // Should not move (no navigable target before canvas)
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    ));
}

// =============================================================================
// Additional edge cases
// =============================================================================

#[test]
fn current_returns_none_when_no_targets() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![]);

    assert!(fm.current_target().is_none());
}

#[test]
fn set_focus_ignores_nonexistent_target() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
    ]);

    fm.set_client_focus(FocusTarget::Button(client::focus_manager::Control::Button(
        client::focus_manager::PageButton::Login(client::pages::login::LoginButton::SshKey),
    ))); // Doesn't exist

    // Should stay at Button(0)
    assert!(matches!(
        fm.current_target(),
        Some(FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login)
        )))
    ));
}

#[test]
fn enter_section_at_sets_correct_state() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Section(tui_pages::SectionId(1)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);

    fm.enter_section_at(tui_pages::SectionId(1), 5, 3); // Enter section 1 at item 3

    assert!(fm.is_inside_section());
    let (section_id, item_index) = fm.current_section().unwrap();
    assert_eq!(section_id, tui_pages::SectionId(1));
    assert_eq!(item_index, 3);
}

#[test]
fn enter_section_at_clamps_index_to_valid_range() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Section(tui_pages::SectionId(0)),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
    ]);

    fm.enter_section_at(tui_pages::SectionId(0), 3, 99); // Try to start at item 99, but max is 2

    let (_, item_index) = fm.current_section().unwrap();
    assert_eq!(item_index, 2); // Should clamp to last valid item
}

#[test]
fn clear_overlay_closes_any_overlay() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.open_client_overlay(FocusTarget::Overlay(
        client::focus_manager::Control::Sidebar,
    ));

    fm.clear_overlay();

    assert!(!fm.has_overlay());
}

#[test]
fn hide_dialog_only_closes_dialog() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_dialog(DialogData::new(
        "Confirm",
        "Continue?",
        vec!["OK".to_string()],
        DialogPurpose::ConfirmDeleteColumns,
    ));

    fm.hide_dialog();

    // Dialog should be closed, but simple overlay remains
    assert!(!fm.is_dialog_visible());
    // Note: we didn't have a Sidebar open before, so nothing to assert
}

#[test]
fn mode_hint_returns_backup_for_empty_state() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![]);

    let hint = fm.mode_hint();

    // Should return a valid mode hint (Global fallback)
    use client::focus_manager::target::ModeHint;
    assert!(
        matches!(hint, ModeHint::Stack(modes) if modes.contains(&client::focus_manager::KeyMode::Global))
    );
}

#[test]
fn is_on_canvas_checks_current_target() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Component(tui_pages::ComponentId(0)),
    ]);

    assert!(!fm.is_on_canvas_target());

    fm.next_client();

    assert!(fm.is_on_canvas_target());
}

#[test]
fn is_on_button_checks_current_target() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Component(tui_pages::ComponentId(0)),
    ]);

    assert!(fm.is_on_button_target());

    fm.next_client();

    assert!(!fm.is_on_button_target());
}

#[test]
fn picker_push_pop_char() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);
    fm.show_picker(PickerData::with_entries(vec![PickerEntry::new(
        "test",
        vec![],
    )]));

    assert!(fm.picker_push_char('a'));
    assert!(fm.picker_push_char('b'));
    assert!(fm.picker_push_char('c'));

    let picker = fm.with_picker(Clone::clone).unwrap();
    assert_eq!(picker.input_ref().text(), "abc");

    assert!(fm.picker_pop_char());
    let picker = fm.with_picker(Clone::clone).unwrap();
    assert_eq!(picker.input_ref().text(), "ab");
}

#[test]
fn add_target_prevents_duplicates() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Login,
        )),
    )]);

    fm.add_client_target(FocusTarget::Button(client::focus_manager::Control::Button(
        client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
    ))); // Add same target
    fm.add_client_target(FocusTarget::Button(client::focus_manager::Control::Button(
        client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
    )));

    // Should only have 2 targets, not 3
    assert_eq!(fm.client_targets().len(), 2);
}

#[test]
fn remove_target_adjusts_index() {
    let mut fm = FocusManager::new();
    fm.register_client_page(vec![
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Return),
        )),
        FocusTarget::Button(client::focus_manager::Control::Button(
            client::focus_manager::PageButton::Login(
                client::pages::login::LoginButton::Connections,
            ),
        )),
    ]);
    fm.next_client(); // Index = 1
    fm.next_client(); // Index = 2

    fm.remove_client_target(&FocusTarget::Button(
        client::focus_manager::Control::Button(client::focus_manager::PageButton::Login(
            client::pages::login::LoginButton::Connections,
        )),
    ));

    // Index should clamp down to valid range
    assert!(fm.client_index() < fm.client_targets().len());
}
