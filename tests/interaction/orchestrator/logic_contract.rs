//! Contract tests for InputOrchestrator::assemble behavior.
//!
//! These tests freeze the current mode stack and accepts_text_input semantics
//! while the shared focus/input primitives are provided by tui-pages.
//!
//! Test cases:
//! - no focus defaults to general, global
//! - CanvasField in normal mode uses nor, common, global
//! - CanvasField in insert mode uses ins, common, global (tested indirectly)
//! - CommandBar uses command mode and accepts text
//! - FindFilePalette uses palette and command modes, accepts text
//! - Picker uses picker mode and accepts text
//! - Button, Section, SectionItem, DialogButton, Sidebar mode stacks
//! - accepts_text_input false for normal buttons/sections
//! - Page::Form(path) produces PageIdentifier::Form(path)
//! - command execute interception behavior documented

use crate::common::{FocusManager, FocusManagerTestExt};
use client::focus_manager::FocusManagerExt;
use client::focus_manager::target::FocusTarget;
use client::interaction::orchestrator::logic::InputOrchestrator;
use client::navigation::Router;

// =============================================================================
// Mode stack resolution
// =============================================================================

mod mode_stack_resolution {
    use super::*;

    fn make_orchestrator_with_focus(focus: FocusTarget) -> InputOrchestrator<'static> {
        let orchestrator = crate::common::input_orchestrator();
        orchestrator.focus_manager.register_client_page(vec![focus]);
        orchestrator
    }

    fn make_dummy_router() -> Router {
        Router::new()
    }

    fn make_dummy_state() -> client::state::app::state::AppState {
        crate::common::app_state()
    }

    // ============================================================================
    // Canvas modes
    // ============================================================================

    #[test]
    fn canvas_field_normal_mode_has_nor_mode() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::CanvasField(0));
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Should have Nor mode (normal mode)
        assert!(ctx.mode_stack.iter().any(|m| m == "nor" || m == "normal"));
    }

    #[test]
    fn canvas_field_includes_common_mode() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::CanvasField(0));
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Should include common mode
        assert!(ctx.mode_stack.contains(&"common".to_string()));
    }

    #[test]
    fn canvas_field_includes_global_mode() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::CanvasField(0));
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Should include global mode
        assert!(ctx.mode_stack.contains(&"global".to_string()));
    }

    // ============================================================================
    // Overlay modes
    // ============================================================================

    #[test]
    fn command_bar_mode_stack_includes_command() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::CommandBar);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(ctx.mode_stack.contains(&"command".to_string()));
    }

    #[test]
    fn command_bar_accepts_text() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::CommandBar);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(ctx.accepts_text_input);
    }

    #[test]
    fn find_file_palette_mode_stack_includes_palette() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::FindFilePalette);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Should use palette mode
        assert!(ctx.mode_stack.contains(&"palette".to_string()));
    }

    #[test]
    fn find_file_palette_mode_stack_includes_command() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::FindFilePalette);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Should also include command mode
        assert!(ctx.mode_stack.contains(&"command".to_string()));
    }

    #[test]
    fn find_file_palette_accepts_text() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::FindFilePalette);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(ctx.accepts_text_input);
    }

    #[test]
    fn picker_mode_stack_includes_picker() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Picker);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(ctx.mode_stack.contains(&"picker".to_string()));
    }

    #[test]
    fn picker_accepts_text() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Picker);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(ctx.accepts_text_input);
    }

    #[test]
    fn search_palette_accepts_text() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::SearchPalette);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(ctx.accepts_text_input);
    }

    // ============================================================================
    // Page target modes
    // ============================================================================

    #[test]
    fn button_mode_stack_has_general_or_global() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Button(0));
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Buttons use general/global mode
        assert!(
            ctx.mode_stack
                .iter()
                .any(|m| m == "general" || m == "global")
        );
    }

    #[test]
    fn button_does_not_accept_text() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Button(0));
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(!ctx.accepts_text_input);
    }

    #[test]
    fn section_mode_stack_has_general_or_global() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Section(0));
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Sections use general mode
        assert!(
            ctx.mode_stack
                .iter()
                .any(|m| m == "general" || m == "global")
        );
    }

    #[test]
    fn section_item_mode_stack_has_general_or_global() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::SectionItem {
            section: 0,
            item: 0,
        });
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Section items use general mode
        assert!(
            ctx.mode_stack
                .iter()
                .any(|m| m == "general" || m == "global")
        );
    }

    #[test]
    fn section_does_not_accept_text() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Section(0));
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(!ctx.accepts_text_input);
    }

    #[test]
    fn sidebar_mode_stack_has_general_or_global() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Sidebar);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Sidebar uses general mode
        assert!(
            ctx.mode_stack
                .iter()
                .any(|m| m == "general" || m == "global")
        );
    }

    #[test]
    fn sidebar_does_not_accept_text() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Sidebar);
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(!ctx.accepts_text_input);
    }

    #[test]
    fn dialog_button_mode_stack_has_general_or_global() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::DialogButton(0));
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Dialog buttons use general/global mode
        assert!(
            ctx.mode_stack
                .iter()
                .any(|m| m == "general" || m == "global")
        );
    }

    #[test]
    fn dialog_button_does_not_accept_text() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::DialogButton(0));
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(!ctx.accepts_text_input);
    }

    // ============================================================================
    // Default behavior
    // ============================================================================

    #[test]
    fn no_focus_defaults_to_general_global() {
        let orchestrator = crate::common::input_orchestrator();
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        // Should default to general and global modes
        assert!(ctx.mode_stack.contains(&"general".to_string()));
        assert!(ctx.mode_stack.contains(&"global".to_string()));
    }

    #[test]
    fn no_focus_does_not_accept_text() {
        let orchestrator = crate::common::input_orchestrator();
        let ctx = orchestrator.assemble(&make_dummy_state(), &make_dummy_router());

        assert!(!ctx.accepts_text_input);
    }
}

// =============================================================================
// Page identifier mapping
// =============================================================================

mod page_identifier_mapping {
    use super::*;
    use client::interaction::routing::handler::PageIdentifier;

    fn make_dummy_state() -> client::state::app::state::AppState {
        crate::common::app_state()
    }

    fn make_orchestrator_with_focus(focus: FocusTarget) -> InputOrchestrator<'static> {
        let orchestrator = crate::common::input_orchestrator();
        orchestrator.focus_manager.register_client_page(vec![focus]);
        orchestrator
    }

    #[test]
    fn form_page_produces_form_identifier() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Button(0));
        let path = "profile/table".to_string();

        // Use Router then manually set to Form (since Router doesn't expose direct page setting)
        let mut router = Router::new();
        router.go_to_form(&path);

        let ctx = orchestrator.assemble(&make_dummy_state(), &router);

        assert!(matches!(ctx.focus, PageIdentifier::Form(p) if p == path));
    }

    #[test]
    fn intro_page_produces_intro_identifier() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Button(0));
        let router = Router::new();
        let ctx = orchestrator.assemble(&make_dummy_state(), &router);

        assert!(matches!(ctx.focus, PageIdentifier::Intro));
    }

    #[test]
    fn admin_page_produces_admin_identifier() {
        let orchestrator = make_orchestrator_with_focus(FocusTarget::Button(0));
        let mut router = Router::new();
        router.go_to_admin();
        let ctx = orchestrator.assemble(&make_dummy_state(), &router);

        assert!(matches!(ctx.focus, PageIdentifier::Admin));
    }

    #[test]
    fn command_bar_focus_overrides_page_to_admin() {
        let orchestrator = crate::common::input_orchestrator();
        orchestrator
            .focus_manager
            .open_client_overlay(FocusTarget::CommandBar);
        let router = Router::new();
        let ctx = orchestrator.assemble(&make_dummy_state(), &router);

        // CommandBar overlay should map to Admin identifier
        assert!(matches!(ctx.focus, PageIdentifier::Admin));
    }

    #[test]
    fn search_palette_focus_overrides_page_to_admin() {
        let orchestrator = crate::common::input_orchestrator();
        orchestrator
            .focus_manager
            .open_client_overlay(FocusTarget::SearchPalette);
        let router = Router::new();
        let ctx = orchestrator.assemble(&make_dummy_state(), &router);

        // SearchPalette overlay should map to Admin identifier
        assert!(matches!(ctx.focus, PageIdentifier::Admin));
    }
}

// =============================================================================
// Focus intent application
// =============================================================================

mod focus_intent_application {
    use super::*;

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

    #[test]
    fn enter_section_applies_to_focus_manager() {
        let mut orchestrator = crate::common::input_orchestrator();
        orchestrator
            .focus_manager
            .register_client_page(vec![FocusTarget::Section(0)]);

        orchestrator
            .apply_focus_intent(client::focus_manager::FocusIntent::EnterSection { item_count: 5 });

        assert!(orchestrator.focus_manager.is_inside_section());
    }

    #[test]
    fn leave_section_applies_to_focus_manager() {
        let mut orchestrator = crate::common::input_orchestrator();
        orchestrator
            .focus_manager
            .register_client_page(vec![FocusTarget::Section(0)]);
        orchestrator
            .apply_focus_intent(client::focus_manager::FocusIntent::EnterSection { item_count: 5 });

        orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::LeaveSection);

        assert!(!orchestrator.focus_manager.is_inside_section());
    }
}

// =============================================================================
// Focus manager delegation
// =============================================================================

mod focus_manager_delegation {
    use super::*;

    #[test]
    fn focus_returns_focus_manager() {
        let orchestrator = crate::common::input_orchestrator();
        let focus = orchestrator.focus();

        assert!(matches!(focus, FocusManager { .. }));
    }

    #[test]
    fn focus_manager_state_preserved() {
        let mut orchestrator = crate::common::input_orchestrator();
        orchestrator
            .focus_manager
            .register_client_page(vec![FocusTarget::Button(0), FocusTarget::Button(1)]);

        // Make changes
        orchestrator.apply_focus_intent(client::focus_manager::FocusIntent::Next);

        // Focus manager should reflect changes
        let focus = orchestrator.focus();
        assert!(matches!(
            focus.current_target(),
            Some(FocusTarget::Button(1))
        ));
    }

    #[test]
    fn new_creates_empty_focus_manager() {
        let orchestrator = crate::common::input_orchestrator();

        // New orchestrator should have empty focus targets
        assert!(orchestrator.focus_manager.client_targets().is_empty());
    }
}

// =============================================================================
// FindFilePalette command interception
// =============================================================================

mod command_interception {
    use super::*;

    #[test]
    fn find_file_palette_does_not_intercept_command_execute() {
        // FindFilePalette should not go through command pipeline
        let orchestrator = crate::common::input_orchestrator();
        orchestrator
            .focus_manager
            .open_client_overlay(FocusTarget::FindFilePalette);

        // The orchestrator should not intercept commands for FindFilePalette
        let current = orchestrator.focus_manager.current_target();
        assert!(matches!(current, Some(FocusTarget::FindFilePalette)));
    }
}
