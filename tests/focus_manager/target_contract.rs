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
//! - to_overlay() mapping for CommandBar, SearchPalette, FindFilePalette, Sidebar
//! - Picker and DialogButton(_) are overlays but return None from to_overlay()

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
// to_overlay() mapping
// =============================================================================

#[test]
fn to_overlay_command_bar_maps_to_command_bar() {
    let target = FocusTarget::CommandBar;
    let overlay = target.to_overlay();

    assert!(matches!(overlay, Some(OverlayKind::CommandBar)));
}

#[test]
fn to_overlay_search_palette_maps_to_search_palette() {
    let target = FocusTarget::SearchPalette;
    let overlay = target.to_overlay();

    assert!(matches!(overlay, Some(OverlayKind::SearchPalette)));
}

#[test]
fn to_overlay_find_file_palette_maps_to_find_file_palette() {
    let target = FocusTarget::FindFilePalette;
    let overlay = target.to_overlay();

    assert!(matches!(overlay, Some(OverlayKind::FindFilePalette)));
}

#[test]
fn to_overlay_sidebar_maps_to_sidebar() {
    let target = FocusTarget::Sidebar;
    let overlay = target.to_overlay();

    assert!(matches!(overlay, Some(OverlayKind::Sidebar)));
}

// =============================================================================
// to_overlay() returns None for certain overlays (important distinction!)
// These are overlays but map differently for tui_pages migration
// =============================================================================

#[test]
fn to_overlay_picker_returns_none() {
    let target = FocusTarget::Picker;
    let overlay = target.to_overlay();

    // Picker is an overlay (is_overlay() = true)
    assert!(target.is_overlay());
    // But to_overlay() returns None
    assert!(overlay.is_none());
}

#[test]
fn to_overlay_dialog_button_returns_none() {
    let target = FocusTarget::DialogButton(0);
    let overlay = target.to_overlay();

    // DialogButton is an overlay (is_overlay() = true)
    assert!(target.is_overlay());
    // But to_overlay() returns None
    assert!(overlay.is_none());
}

#[test]
fn to_overlay_canvas_field_returns_none() {
    let target = FocusTarget::CanvasField(0);
    let overlay = target.to_overlay();

    assert!(overlay.is_none());
}

#[test]
fn to_overlay_button_returns_none() {
    let target = FocusTarget::Button(0);
    let overlay = target.to_overlay();

    assert!(overlay.is_none());
}

#[test]
fn to_overlay_section_returns_none() {
    let target = FocusTarget::Section(0);
    let overlay = target.to_overlay();

    assert!(overlay.is_none());
}

// =============================================================================
// is_global() is an alias for is_overlay()
// =============================================================================

#[test]
fn is_global_is_alias_for_is_overlay() {
    let targets = [
        FocusTarget::Sidebar,
        FocusTarget::CommandBar,
        FocusTarget::DialogButton(0),
        FocusTarget::Picker,
        FocusTarget::SearchPalette,
        FocusTarget::FindFilePalette,
    ];

    for target in targets {
        assert_eq!(
            target.is_overlay(),
            target.is_global(),
            "is_global() should be alias for is_overlay() on {:?}",
            target
        );
    }
}

// =============================================================================
// Overlay mapping for tui_pages migration distinction
// =============================================================================

#[test]
fn overlay_classification_for_tui_pages_migration() {
    // This distinction matters when mapping to tui_pages::FocusTarget::Overlay(_)
    // vs ModalItem(_) in the tui_pages library

    // These map to OverlayKind and thus tui_pages::FocusTarget::Overlay(_)
    let overlay_targets = [
        (FocusTarget::CommandBar, Some(OverlayKind::CommandBar)),
        (FocusTarget::SearchPalette, Some(OverlayKind::SearchPalette)),
        (FocusTarget::FindFilePalette, Some(OverlayKind::FindFilePalette)),
        (FocusTarget::Sidebar, Some(OverlayKind::Sidebar)),
    ];

    for (target, expected_overlay) in overlay_targets {
        assert!(
            target.is_overlay(),
            "{:?} should be an overlay",
            target
        );
        assert_eq!(
            target.to_overlay(),
            expected_overlay,
            "{:?} should map to {:?}",
            target,
            expected_overlay
        );
    }

    // These are overlays but need to be handled differently in tui_pages
    // (they may map to ModalItem or similar)
    let modal_targets = [
        FocusTarget::Picker,
        FocusTarget::DialogButton(0),
    ];

    for target in modal_targets {
        assert!(
            target.is_overlay(),
            "{:?} should be an overlay",
            target
        );
        assert!(
            target.to_overlay().is_none(),
            "{:?} should NOT map to OverlayKind (needs special handling)",
            target
        );
    }
}
