// tests/focus_manager/target_contract.rs
//!
//! Contract tests for FocusTarget behavior.
//!
//! These tests freeze the old focus/overlay interpretation so the tui-pages
//! migration can prove equivalence.
//!
//! Test cases:
//! - FocusTarget::mode_hint() for all variants
//! - is_canvas(), is_top_level_navigable(), is_button(), is_overlay()
//! - to_tui() mapping for simple overlays, picker, and dialog buttons

use client::focus_manager::target::{FocusTarget, ModeHint, OverlayKind};
use client::focus_manager::KeyMode;

// =============================================================================
// mode_hint() for all FocusTarget variants
// =============================================================================

mod mode_hint_tests {
    use super::*;

    #[test]
    fn canvas_field_mode_hint_is_canvas() {
        assert_eq!(
            FocusTarget::CanvasField(0).mode_hint(),
            ModeHint::Canvas(&[KeyMode::Common, KeyMode::Global])
        );
    }

    #[test]
    fn internal_canvas_field_mode_hint_is_canvas() {
        assert_eq!(
            FocusTarget::InternalCanvasField(0).mode_hint(),
            ModeHint::Canvas(&[KeyMode::Common, KeyMode::Global])
        );
    }

    #[test]
    fn command_bar_mode_hint_is_command() {
        assert_eq!(
            FocusTarget::CommandBar.mode_hint(),
            ModeHint::Stack(&[KeyMode::Command])
        );
    }

    #[test]
    fn find_file_palette_mode_hint_is_palette_and_command() {
        assert_eq!(
            FocusTarget::FindFilePalette.mode_hint(),
            ModeHint::Stack(&[KeyMode::Palette, KeyMode::Command])
        );
    }

    #[test]
    fn button_mode_hint_is_general() {
        assert_eq!(
            FocusTarget::Button(0).mode_hint(),
            ModeHint::Stack(&[KeyMode::General, KeyMode::Global])
        );
    }

    #[test]
    fn section_mode_hint_is_general() {
        assert_eq!(
            FocusTarget::Section(0).mode_hint(),
            ModeHint::Stack(&[KeyMode::General, KeyMode::Global])
        );
    }

    #[test]
    fn section_item_mode_hint_is_general() {
        assert_eq!(
            FocusTarget::SectionItem { section: 0, item: 0 }.mode_hint(),
            ModeHint::Stack(&[KeyMode::General, KeyMode::Global])
        );
    }

    #[test]
    fn dialog_button_mode_hint_is_general() {
        assert_eq!(
            FocusTarget::DialogButton(0).mode_hint(),
            ModeHint::Stack(&[KeyMode::General, KeyMode::Global])
        );
    }

    #[test]
    fn picker_mode_hint_is_picker() {
        assert_eq!(
            FocusTarget::Picker.mode_hint(),
            ModeHint::Stack(&[KeyMode::Picker, KeyMode::Global])
        );
    }

    #[test]
    fn search_palette_mode_hint_is_general() {
        assert_eq!(
            FocusTarget::SearchPalette.mode_hint(),
            ModeHint::Stack(&[KeyMode::General, KeyMode::Global])
        );
    }

    #[test]
    fn sidebar_mode_hint_is_general() {
        assert_eq!(
            FocusTarget::Sidebar.mode_hint(),
            ModeHint::Stack(&[KeyMode::General, KeyMode::Global])
        );
    }
}

// =============================================================================
// is_canvas() for all FocusTarget variants
// =============================================================================

#[test]
fn is_canvas_for_canvas_field() {
    assert!(FocusTarget::CanvasField(0).is_canvas());
}

#[test]
fn is_canvas_for_internal_canvas_field() {
    assert!(FocusTarget::InternalCanvasField(0).is_canvas());
}

#[test]
fn is_not_canvas_for_button() {
    assert!(!FocusTarget::Button(0).is_canvas());
}

#[test]
fn is_not_canvas_for_section() {
    assert!(!FocusTarget::Section(0).is_canvas());
}

#[test]
fn is_not_canvas_for_sidebar() {
    assert!(!FocusTarget::Sidebar.is_canvas());
}

#[test]
fn is_not_canvas_for_picker() {
    assert!(!FocusTarget::Picker.is_canvas());
}

#[test]
fn is_not_canvas_for_dialog_button() {
    assert!(!FocusTarget::DialogButton(0).is_canvas());
}

// =============================================================================
// is_top_level_navigable() for all FocusTarget variants
// =============================================================================

#[test]
fn is_top_level_navigable_for_canvas_field() {
    assert!(FocusTarget::CanvasField(0).is_top_level_navigable());
}

#[test]
fn is_not_top_level_navigable_for_internal_canvas_field() {
    assert!(!FocusTarget::InternalCanvasField(0).is_top_level_navigable());
}

#[test]
fn is_top_level_navigable_for_button() {
    assert!(FocusTarget::Button(0).is_top_level_navigable());
}

#[test]
fn is_top_level_navigable_for_sidebar() {
    assert!(FocusTarget::Sidebar.is_top_level_navigable());
}

#[test]
fn is_top_level_navigable_for_picker() {
    assert!(FocusTarget::Picker.is_top_level_navigable());
}

// =============================================================================
// is_button() for all FocusTarget variants
// =============================================================================

#[test]
fn is_button_for_button_variant() {
    assert!(FocusTarget::Button(0).is_button());
}

#[test]
fn is_not_button_for_canvas_field() {
    assert!(!FocusTarget::CanvasField(0).is_button());
}

#[test]
fn is_not_button_for_section() {
    assert!(!FocusTarget::Section(0).is_button());
}

#[test]
fn is_not_button_for_dialog_button() {
    // DialogButton is NOT a button, it's a different focus target
    assert!(!FocusTarget::DialogButton(0).is_button());
}

#[test]
fn is_not_button_for_sidebar() {
    assert!(!FocusTarget::Sidebar.is_button());
}

// =============================================================================
// is_overlay() for all FocusTarget variants
// =============================================================================

#[test]
fn is_overlay_for_sidebar() {
    assert!(FocusTarget::Sidebar.is_overlay());
}

#[test]
fn is_overlay_for_command_bar() {
    assert!(FocusTarget::CommandBar.is_overlay());
}

#[test]
fn is_overlay_for_dialog_button() {
    assert!(FocusTarget::DialogButton(0).is_overlay());
}

#[test]
fn is_overlay_for_picker() {
    assert!(FocusTarget::Picker.is_overlay());
}

#[test]
fn is_overlay_for_search_palette() {
    assert!(FocusTarget::SearchPalette.is_overlay());
}

#[test]
fn is_overlay_for_find_file_palette() {
    assert!(FocusTarget::FindFilePalette.is_overlay());
}

#[test]
fn is_not_overlay_for_canvas_field() {
    assert!(!FocusTarget::CanvasField(0).is_overlay());
}

#[test]
fn is_not_overlay_for_button() {
    assert!(!FocusTarget::Button(0).is_overlay());
}

#[test]
fn is_not_overlay_for_section() {
    assert!(!FocusTarget::Section(0).is_overlay());
}

// =============================================================================
// Overlay mapping for tui_pages migration distinction
// =============================================================================

#[test]
fn overlay_classification_for_tui_pages_migration() {
    let overlay_targets = [
        (FocusTarget::CommandBar, OverlayKind::CommandBar),
        (FocusTarget::SearchPalette, OverlayKind::SearchPalette),
        (FocusTarget::FindFilePalette, OverlayKind::FindFilePalette),
        (FocusTarget::Sidebar, OverlayKind::Sidebar),
        (FocusTarget::Picker, OverlayKind::Picker),
    ];

    for (target, expected_overlay) in overlay_targets {
        assert!(
            target.is_overlay(),
            "{:?} should be an overlay",
            target
        );
        assert!(matches!(
            target.to_tui(),
            tui_pages::FocusTarget::Overlay(kind) if kind == expected_overlay
        ));
    }

    let dialog_button = FocusTarget::DialogButton(0);
    assert!(dialog_button.is_overlay());
    assert!(matches!(
        dialog_button.to_tui(),
        tui_pages::FocusTarget::ModalItem(0)
    ));
}
