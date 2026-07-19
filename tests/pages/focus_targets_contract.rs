//! Page focus target contracts for the current client page states.

use client::buffer::PrintPreviewData;
use client::focus_manager::{FocusTarget, Focusable};
use client::pages::add_logic::state::{AddLogicButton, AddLogicPageState, AddLogicSection};
use client::pages::add_table::data::AddTableStep;
use client::pages::add_table::state::{AddTableButton, AddTablePageState, AddTableSection};
use client::pages::add_validation::state::{
    ADD_VALIDATION_COLUMNS_SECTION, ADD_VALIDATION_LIBRARY_SECTION, ADD_VALIDATION_PREVIEW_SECTION,
    AddValidationButton, AddValidationPageState,
};
use client::pages::add_validation_rule::state::{
    ADD_RULE_GUIDE_SECTION, AddValidationRuleButton, AddValidationRulePageState,
};
use client::pages::add_validation_rule_picker::state::{
    AddValidationRulePickerButton, AddValidationRulePickerPageState, RULE_MENU_SECTION,
};
use client::pages::add_validation_set::state::{
    ADD_VALIDATION_SET_SETS_SECTION, AddValidationSetButton, AddValidationSetPageState,
};
use client::pages::admin::admin::state::{AdminButton, AdminSection};
use client::pages::admin::main::state::{NonAdminButton, NonAdminSection};
use client::pages::admin::{AdminState, NonAdminState};
use client::pages::intro::{IntroButton, IntroState};
use client::pages::login::{LoginButton, LoginFormState};
use client::pages::print::state::{PrintPreviewButton, PrintPreviewState};
use client::pages::register::{RegisterButton, RegisterFormState};

fn assert_nonempty(targets: &[FocusTarget]) {
    assert!(!targets.is_empty(), "page should expose focus targets");
}

#[test]
fn intro_default_focus_targets_are_exact() {
    assert_eq!(
        IntroState::default().focus_targets(),
        vec![
            FocusTarget::Button(IntroButton::Continue.index()),
            FocusTarget::Button(IntroButton::Admin.index()),
            FocusTarget::Button(IntroButton::Login.index()),
            FocusTarget::Button(IntroButton::Register.index()),
            FocusTarget::Button(IntroButton::DocumentArchive.index()),
        ]
    );
}

#[test]
fn login_default_focus_targets_are_exact() {
    assert_eq!(
        LoginFormState::new().focus_targets(),
        vec![
            FocusTarget::CanvasField(0),
            FocusTarget::CanvasField(1),
            FocusTarget::Button(LoginButton::Login.index()),
            FocusTarget::Button(LoginButton::Return.index()),
        ]
    );
}

#[test]
fn documents_focus_targets_are_exact() {
    let mut data = PrintPreviewData::empty();
    data.document_run_id = 1;
    data.rendered_output = "document".to_string();

    assert_eq!(
        PrintPreviewState::new(data).focus_targets(),
        vec![
            FocusTarget::Button(PrintPreviewButton::Edit.index()),
            FocusTarget::Button(PrintPreviewButton::Close.index()),
        ]
    );
}

#[test]
fn register_default_focus_targets_are_exact() {
    assert_eq!(
        RegisterFormState::new().focus_targets(),
        vec![
            FocusTarget::CanvasField(0),
            FocusTarget::CanvasField(1),
            FocusTarget::CanvasField(2),
            FocusTarget::CanvasField(3),
            FocusTarget::CanvasField(4),
            FocusTarget::CanvasField(5),
            FocusTarget::CanvasField(6),
            FocusTarget::Button(RegisterButton::Register.index()),
            FocusTarget::Button(RegisterButton::Return.index()),
        ]
    );
}

#[test]
fn admin_default_focus_targets_are_exact() {
    assert_eq!(
        AdminState::default().focus_targets(),
        vec![
            FocusTarget::Section(AdminSection::Profiles as usize),
            FocusTarget::Section(AdminSection::Tables as usize),
            FocusTarget::Section(AdminSection::Columns as usize),
            FocusTarget::Button(AdminButton::AddLogic.index()),
            FocusTarget::Button(AdminButton::AddValidation.index()),
            FocusTarget::Button(AdminButton::AddRule.index()),
            FocusTarget::Button(AdminButton::AddTable.index()),
            FocusTarget::Button(AdminButton::Import.index()),
            FocusTarget::Button(AdminButton::Export.index()),
            FocusTarget::Button(AdminButton::Logout.index()),
        ]
    );
}

#[test]
fn non_admin_default_focus_targets_are_exact() {
    assert_eq!(
        NonAdminState::default().focus_targets(),
        vec![
            FocusTarget::Section(NonAdminSection::Profiles as usize),
            FocusTarget::Button(NonAdminButton::Print.index()),
            FocusTarget::Button(NonAdminButton::Return.index()),
        ]
    );
}

#[test]
fn add_table_columns_step_focus_targets_are_exact() {
    let page = AddTablePageState::new("profile".to_string());

    assert_eq!(
        page.focus_targets(),
        vec![
            FocusTarget::CanvasField(0),
            FocusTarget::CanvasField(1),
            FocusTarget::CanvasField(2),
            FocusTarget::CanvasField(3),
            FocusTarget::CanvasField(4),
            FocusTarget::CanvasField(5),
            FocusTarget::Button(AddTableButton::AddColumn.index()),
            FocusTarget::Section(AddTableSection::Columns as usize),
            FocusTarget::Button(AddTableButton::Continue.index()),
            FocusTarget::Button(AddTableButton::DeleteColumn.index()),
            FocusTarget::Button(AddTableButton::Cancel.index()),
        ]
    );
}

#[test]
fn add_table_options_step_removes_canvas_fields() {
    let mut page = AddTablePageState::new("profile".to_string());
    page.state.step = AddTableStep::Options;

    assert_eq!(
        page.focus_targets(),
        vec![
            FocusTarget::Section(AddTableSection::Columns as usize),
            FocusTarget::Section(AddTableSection::Relations as usize),
            FocusTarget::Section(AddTableSection::Preview as usize),
            FocusTarget::Button(AddTableButton::Back.index()),
            FocusTarget::Button(AddTableButton::Save.index()),
            FocusTarget::Button(AddTableButton::Cancel.index()),
        ]
    );
}

#[test]
fn add_validation_default_focus_targets_are_exact() {
    let page = AddValidationPageState::new(
        "profile".to_string(),
        1,
        "table".to_string(),
        "column".to_string(),
    );

    assert_eq!(
        page.focus_targets(),
        vec![
            FocusTarget::Section(ADD_VALIDATION_COLUMNS_SECTION),
            FocusTarget::Section(ADD_VALIDATION_LIBRARY_SECTION),
            FocusTarget::Section(ADD_VALIDATION_PREVIEW_SECTION),
            FocusTarget::Button(AddValidationButton::Save.index()),
            FocusTarget::Button(AddValidationButton::Remove.index()),
            FocusTarget::Button(AddValidationButton::Cancel.index()),
        ]
    );
}

#[test]
fn add_validation_rule_unconfirmed_focuses_guide_then_buttons() {
    let page = AddValidationRulePageState::new("profile".to_string(), true, true);

    assert_eq!(
        page.focus_targets(),
        vec![
            FocusTarget::Section(ADD_RULE_GUIDE_SECTION),
            FocusTarget::Button(AddValidationRuleButton::SaveInline.index()),
            FocusTarget::Button(AddValidationRuleButton::SaveGlobal.index()),
            FocusTarget::Button(AddValidationRuleButton::Cancel.index()),
        ]
    );
}

#[test]
fn add_validation_rule_global_mode_hides_inline_button() {
    let page = AddValidationRulePageState::new("profile".to_string(), false, false);

    assert_eq!(
        page.focus_targets(),
        vec![
            FocusTarget::Section(ADD_RULE_GUIDE_SECTION),
            FocusTarget::Button(AddValidationRuleButton::SaveGlobal.index()),
            FocusTarget::Button(AddValidationRuleButton::Cancel.index()),
        ]
    );
}

#[test]
fn add_validation_rule_picker_default_focus_targets_are_exact() {
    assert_eq!(
        AddValidationRulePickerPageState::new("profile".to_string()).focus_targets(),
        vec![
            FocusTarget::Section(RULE_MENU_SECTION),
            FocusTarget::Button(AddValidationRulePickerButton::Back.index()),
        ]
    );
}

#[test]
fn add_validation_set_default_focus_targets_are_exact() {
    assert_eq!(
        AddValidationSetPageState::new("profile".to_string()).focus_targets(),
        vec![
            FocusTarget::Section(ADD_VALIDATION_SET_SETS_SECTION),
            FocusTarget::Button(AddValidationSetButton::NewSet.index()),
            FocusTarget::Button(AddValidationSetButton::GlobalRule.index()),
            FocusTarget::Button(AddValidationSetButton::Remove.index()),
            FocusTarget::Button(AddValidationSetButton::Cancel.index()),
        ]
    );
}

#[test]
fn add_logic_focus_targets_include_internal_script_editor() {
    let targets = AddLogicPageState::new(
        "profile".to_string(),
        1,
        "table".to_string(),
        "column".to_string(),
    )
    .focus_targets();

    assert_eq!(
        targets,
        vec![
            FocusTarget::CanvasField(0),
            FocusTarget::CanvasField(1),
            FocusTarget::InternalCanvasField(2),
            FocusTarget::Section(AddLogicSection::ScriptPreview as usize),
            FocusTarget::Button(AddLogicButton::Save.index()),
            FocusTarget::Button(AddLogicButton::Cancel.index()),
        ]
    );
    assert!(!targets[2].is_top_level_navigable());
}

#[test]
fn every_default_page_has_at_least_one_focus_target() {
    let pages = vec![
        IntroState::default().focus_targets(),
        LoginFormState::new().focus_targets(),
        RegisterFormState::new().focus_targets(),
        AdminState::default().focus_targets(),
        NonAdminState::default().focus_targets(),
        AddTablePageState::new("profile".to_string()).focus_targets(),
        AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        )
        .focus_targets(),
        AddValidationRulePageState::new("profile".to_string(), true, true).focus_targets(),
        AddValidationRulePickerPageState::new("profile".to_string()).focus_targets(),
        AddValidationSetPageState::new("profile".to_string()).focus_targets(),
        AddLogicPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        )
        .focus_targets(),
    ];

    for targets in pages {
        assert_nonempty(&targets);
    }
}
