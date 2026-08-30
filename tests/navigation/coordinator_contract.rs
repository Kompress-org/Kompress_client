// tests/navigation/coordinator_contract.rs
//!
//! Contract tests for AppView -> PageIdentifier conversion.
//!
//! These tests freeze the current AppView -> PageIdentifier mapping used by
//! action routing.
//!
//! Test cases:
//! - Intro, Login, Register, Admin, NonAdmin
//! - AddValidation { .. }
//! - AddValidationSet { .. }
//! - AddValidationRule { .. }
//! - AddValidationRulePicker { .. }
//! - AddTable { .. }
//! - AddLogic { .. }
//! - Form(path) preserves the path
//! - Scratch maps to PageIdentifier::Admin

use client::buffer::{AppView, PrintContext, PrintPreviewData};
use client::interaction::routing::handler::PageIdentifier;

// =============================================================================
// Simple view mappings
// =============================================================================

#[test]
fn intro_maps_to_intro() {
    let view = AppView::Intro;
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::Intro));
}

#[test]
fn auth_maps_to_auth() {
    let view = AppView::Auth;
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::Auth));
}

#[test]
fn login_maps_to_login() {
    let view = AppView::Login;
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::Login));
}

#[test]
fn register_maps_to_register() {
    let view = AppView::Register;
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::Register));
}

#[test]
fn admin_maps_to_admin() {
    let view = AppView::Admin;
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::Admin));
}

#[test]
fn non_admin_maps_to_non_admin() {
    let view = AppView::NonAdmin;
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::NonAdmin));
}

#[test]
fn preview_maps_to_preview() {
    let view = AppView::Preview {
        target: client::pages::ledger::preview::target("profile", 42),
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::Preview));
}

#[test]
fn print_maps_to_non_admin_even_with_form_context() {
    let view = AppView::Print {
        context: Some(PrintContext {
            path: "profile/table".to_string(),
            profile_name: "profile".to_string(),
            table_name: "table".to_string(),
            row_id: 1,
            position: 1,
            enabled_typst_templates: Vec::new(),
        }),
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::NonAdmin));
}

#[test]
fn print_preview_maps_to_non_admin_even_with_form_context() {
    let view = AppView::PrintPreview {
        data: PrintPreviewData {
            context: Some(PrintContext {
                path: "profile/table".to_string(),
                profile_name: "profile".to_string(),
                table_name: "table".to_string(),
                row_id: 1,
                position: 1,
                enabled_typst_templates: Vec::new(),
            }),
            document_run_id: 1,
            schema_id: None,
            version_number: 1,
            source_records: Vec::new(),
            template_name: None,
            template_kind: None,
            template_path: None,
            data_json: "{}".to_string(),
            rendered_output: String::new(),
            output_path: None,
            archive_entries: Vec::new(),
        },
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::NonAdmin));
}

// =============================================================================
// AddValidation variants (ignores parameters, just maps to variant)
// =============================================================================

#[test]
fn add_validation_maps_to_add_validation() {
    let view = AppView::AddValidation {
        profile_name: "test_profile".to_string(),
        table_id: 123,
        table_name: "test_table".to_string(),
        target_column: "test_column".to_string(),
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::AddValidation));
}

#[test]
fn add_validation_with_different_params_still_maps_to_add_validation() {
    let view = AppView::AddValidation {
        profile_name: "different_profile".to_string(),
        table_id: 456,
        table_name: "different_table".to_string(),
        target_column: "different_column".to_string(),
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::AddValidation));
}

// =============================================================================
// AddValidationSet variant
// =============================================================================

#[test]
fn add_validation_set_maps_to_add_validation_set() {
    let view = AppView::AddValidationSet {
        profile_name: "test_profile".to_string(),
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::AddValidationSet));
}

// =============================================================================
// AddValidationRule variant
// =============================================================================

#[test]
fn add_validation_rule_maps_to_add_validation_rule() {
    let view = AppView::AddValidationRule {
        profile_name: "test_profile".to_string(),
        set_local: false,
        return_to_set: true,
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::AddValidationRule));
}

#[test]
fn add_validation_rule_with_set_local_true_maps_to_add_validation_rule() {
    let view = AppView::AddValidationRule {
        profile_name: "test_profile".to_string(),
        set_local: true,
        return_to_set: false,
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::AddValidationRule));
}

// =============================================================================
// AddValidationRulePicker variant
// =============================================================================

#[test]
fn add_validation_rule_picker_maps_to_add_validation_rule_picker() {
    let view = AppView::AddValidationRulePicker {
        profile_name: "test_profile".to_string(),
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::AddValidationRulePicker));
}

// =============================================================================
// AddTable variant
// =============================================================================

#[test]
fn add_table_maps_to_add_table() {
    let view = AppView::AddTable {
        profile_name: "test_profile".to_string(),
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::AddTable));
}

// =============================================================================
// AddLogic variant
// =============================================================================

#[test]
fn add_logic_maps_to_add_logic() {
    let view = AppView::AddLogic {
        profile_name: "test_profile".to_string(),
        table_id: 123,
        table_name: "test_table".to_string(),
        target_column: "test_column".to_string(),
    };
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::AddLogic));
}

// =============================================================================
// Form preserves the path
// =============================================================================

#[test]
fn form_preserves_simple_path() {
    let view = AppView::Form("profile".to_string());
    let page_id = PageIdentifier::from(&view);

    match page_id {
        PageIdentifier::Form(path) => {
            assert_eq!(path, "profile");
        }
        _ => panic!("Expected Form, got {:?}", page_id),
    }
}

#[test]
fn form_preserves_nested_path() {
    let view = AppView::Form("users/profile/contact".to_string());
    let page_id = PageIdentifier::from(&view);

    match page_id {
        PageIdentifier::Form(path) => {
            assert_eq!(path, "users/profile/contact");
        }
        _ => panic!("Expected Form, got {:?}", page_id),
    }
}

#[test]
fn form_preserves_deeply_nested_path() {
    let view = AppView::Form("a/b/c/d/e/f".to_string());
    let page_id = PageIdentifier::from(&view);

    match page_id {
        PageIdentifier::Form(path) => {
            assert_eq!(path, "a/b/c/d/e/f");
        }
        _ => panic!("Expected Form, got {:?}", page_id),
    }
}

#[test]
fn form_preserves_empty_path() {
    let view = AppView::Form("".to_string());
    let page_id = PageIdentifier::from(&view);

    match page_id {
        PageIdentifier::Form(path) => {
            assert_eq!(path, "");
        }
        _ => panic!("Expected Form, got {:?}", page_id),
    }
}

#[test]
fn form_preserves_path_with_special_chars() {
    let view = AppView::Form("table_name/field-name_123".to_string());
    let page_id = PageIdentifier::from(&view);

    match page_id {
        PageIdentifier::Form(path) => {
            assert_eq!(path, "table_name/field-name_123");
        }
        _ => panic!("Expected Form, got {:?}", page_id),
    }
}

// =============================================================================
// Scratch maps to Admin (fallback)
// =============================================================================

#[test]
fn scratch_maps_to_admin() {
    let view = AppView::Scratch;
    let page_id = PageIdentifier::from(&view);

    assert!(matches!(page_id, PageIdentifier::Admin));
}

// =============================================================================
// Consistency: All variants should map correctly
// =============================================================================

#[test]
fn all_app_view_variants_map_to_page_identifier() {
    // This test ensures all variants are covered
    let views: Vec<AppView> = vec![
        AppView::Intro,
        AppView::Login,
        AppView::Register,
        AppView::Admin,
        AppView::NonAdmin,
        AppView::AddValidation {
            profile_name: "test".to_string(),
            table_id: 1,
            table_name: "test".to_string(),
            target_column: "test".to_string(),
        },
        AppView::AddValidationSet {
            profile_name: "test".to_string(),
        },
        AppView::AddValidationRule {
            profile_name: "test".to_string(),
            set_local: false,
            return_to_set: false,
        },
        AppView::AddValidationRulePicker {
            profile_name: "test".to_string(),
        },
        AppView::AddTable {
            profile_name: "test".to_string(),
        },
        AppView::AddLogic {
            profile_name: "test".to_string(),
            table_id: 1,
            table_name: "test".to_string(),
            target_column: "test".to_string(),
        },
        AppView::Form("test/path".to_string()),
        AppView::Scratch,
    ];

    for view in views {
        let page_id = PageIdentifier::from(&view);
        // Just ensure it doesn't panic and produces a valid PageIdentifier
        assert!(
            matches!(
                page_id,
                PageIdentifier::Intro
                    | PageIdentifier::Login
                    | PageIdentifier::Register
                    | PageIdentifier::Admin
                    | PageIdentifier::NonAdmin
                    | PageIdentifier::AddValidation
                    | PageIdentifier::AddValidationSet
                    | PageIdentifier::AddValidationRule
                    | PageIdentifier::AddValidationRulePicker
                    | PageIdentifier::AddTable
                    | PageIdentifier::AddLogic
                    | PageIdentifier::Form(_)
            ),
            "View {:?} produced unexpected PageIdentifier {:?}",
            view,
            page_id
        );
    }
}

// =============================================================================
// Round-trip: Convert AppView -> PageIdentifier preserves semantic info
// =============================================================================

#[test]
fn page_identifier_form_preserves_semantic_identity() {
    // Two Form views with different paths should produce different PageIdentifiers
    let view1 = AppView::Form("path/one".to_string());
    let view2 = AppView::Form("path/two".to_string());

    let page_id1 = PageIdentifier::from(&view1);
    let page_id2 = PageIdentifier::from(&view2);

    assert_ne!(page_id1, page_id2);
}

#[test]
fn same_form_path_produces_same_page_identifier() {
    let path = "same/path";
    let view1 = AppView::Form(path.to_string());
    let view2 = AppView::Form(path.to_string());

    let page_id1 = PageIdentifier::from(&view1);
    let page_id2 = PageIdentifier::from(&view2);

    assert_eq!(page_id1, page_id2);
}

#[test]
fn add_validation_parameter_differences_ignored() {
    // AddValidation with different parameters should produce same PageIdentifier
    let view1 = AppView::AddValidation {
        profile_name: "profile_a".to_string(),
        table_id: 1,
        table_name: "table_a".to_string(),
        target_column: "col_a".to_string(),
    };
    let view2 = AppView::AddValidation {
        profile_name: "profile_b".to_string(),
        table_id: 2,
        table_name: "table_b".to_string(),
        target_column: "col_b".to_string(),
    };

    let page_id1 = PageIdentifier::from(&view1);
    let page_id2 = PageIdentifier::from(&view2);

    assert_eq!(page_id1, page_id2);
}
