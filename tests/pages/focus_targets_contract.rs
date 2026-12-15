//! Page focus target contracts for the current client page states.

use client::buffer::PrintPreviewData;
use client::focus_manager::FocusTarget;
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
use client::pages::admin::{AdminState, NonAdminState};
use client::pages::auth::{AuthButton, AuthPageState};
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
        IntroState::default().page_spec().focus_targets,
        vec![
            FocusTarget::Button(client::focus_manager::Control::Button(
                (IntroButton::Continue).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (IntroButton::Admin).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (IntroButton::Auth).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (IntroButton::DocumentArchive).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (IntroButton::PostingTemplates).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (IntroButton::Keybindings).into()
            )),
        ]
    );
}

#[test]
fn auth_session_focus_targets_are_exact() {
    let mut state = crate::common::app_state();
    state.auth_state.auth_token = Some("test-session".into());
    assert_eq!(
        AuthPageState.page_spec(&state).focus_targets,
        vec![
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::Login).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::Register).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::ChangePassword).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::ResetPassword).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::Security).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::SshKeys).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::Logout).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::Return).into()
            )),
        ]
    );

    assert_eq!(
        AuthPageState
            .page_spec(&crate::common::app_state())
            .focus_targets,
        vec![
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::Login).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::Register).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::ChangePassword).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::ResetPassword).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AuthButton::Return).into()
            )),
        ]
    );
}

#[test]
fn login_default_focus_targets_are_exact() {
    assert_eq!(
        LoginFormState::new().page_spec().focus_targets,
        vec![
            FocusTarget::Component(tui_pages::ComponentId(0)),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (LoginButton::Login).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (LoginButton::SshKey).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (LoginButton::Connections).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (LoginButton::Return).into()
            )),
        ]
    );
}

#[test]
fn documents_focus_targets_are_exact() {
    let mut data = PrintPreviewData::empty();
    data.document_run_id = 1;
    data.rendered_output = "document".to_string();
    assert_eq!(
        PrintPreviewState::new(data.clone()).page_spec().focus_targets,
        vec![FocusTarget::Button(client::focus_manager::Control::Button(
            (PrintPreviewButton::Close).into()
        ))]
    );
    data.draft_version = Some(1);

    assert_eq!(
        PrintPreviewState::new(data).page_spec().focus_targets,
        vec![
            FocusTarget::Button(client::focus_manager::Control::Button(
                (PrintPreviewButton::Edit).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (PrintPreviewButton::Close).into()
            )),
        ]
    );
}

#[test]
fn register_default_focus_targets_are_exact() {
    assert_eq!(
        RegisterFormState::new().page_spec().focus_targets,
        vec![
            FocusTarget::Component(tui_pages::ComponentId(0)),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (RegisterButton::Register).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (RegisterButton::Return).into()
            )),
        ]
    );
}

#[test]
fn add_table_options_step_removes_canvas_fields() {
    let mut page = AddTablePageState::new("profile".to_string());
    page.state_mut().step = AddTableStep::Options;

    assert_eq!(
        page.page_spec().focus_targets,
        vec![
            FocusTarget::Section(AddTableSection::Columns.id()),
            FocusTarget::Section(AddTableSection::Relations.id()),
            FocusTarget::Section(AddTableSection::Preview.id()),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddTableButton::Back).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddTableButton::Save).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddTableButton::Cancel).into()
            )),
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
        page.page_spec().focus_targets,
        vec![
            FocusTarget::Section(ADD_VALIDATION_COLUMNS_SECTION),
            FocusTarget::Section(ADD_VALIDATION_LIBRARY_SECTION),
            FocusTarget::Section(ADD_VALIDATION_PREVIEW_SECTION),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationButton::Save).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationButton::Remove).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationButton::Cancel).into()
            )),
        ]
    );
}

#[test]
fn add_validation_rule_unconfirmed_focuses_guide_then_buttons() {
    let page = AddValidationRulePageState::new("profile".to_string(), true, true);

    assert_eq!(
        page.page_spec().focus_targets,
        vec![
            FocusTarget::Section(ADD_RULE_GUIDE_SECTION),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationRuleButton::SaveInline).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationRuleButton::SaveGlobal).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationRuleButton::Cancel).into()
            )),
        ]
    );
}

#[test]
fn add_validation_rule_global_mode_hides_inline_button() {
    let page = AddValidationRulePageState::new("profile".to_string(), false, false);

    assert_eq!(
        page.page_spec().focus_targets,
        vec![
            FocusTarget::Section(ADD_RULE_GUIDE_SECTION),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationRuleButton::SaveGlobal).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationRuleButton::Cancel).into()
            )),
        ]
    );
}

#[test]
fn add_validation_rule_picker_default_focus_targets_are_exact() {
    assert_eq!(
        AddValidationRulePickerPageState::new("profile".to_string())
            .page_spec()
            .focus_targets,
        vec![
            FocusTarget::Section(RULE_MENU_SECTION),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationRulePickerButton::Back).into()
            )),
        ]
    );
}

#[test]
fn add_validation_set_default_focus_targets_are_exact() {
    assert_eq!(
        AddValidationSetPageState::new("profile".to_string())
            .page_spec()
            .focus_targets,
        vec![
            FocusTarget::Section(ADD_VALIDATION_SET_SETS_SECTION),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationSetButton::NewSet).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationSetButton::GlobalRule).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationSetButton::Remove).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddValidationSetButton::Cancel).into()
            )),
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
    .page_spec()
    .focus_targets;

    assert_eq!(
        targets,
        vec![
            FocusTarget::Component(tui_pages::ComponentId(0)),
            FocusTarget::InternalComponent(client::focus_manager::SCRIPT_EDITOR),
            FocusTarget::Section(AddLogicSection::ScriptPreview.id()),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddLogicButton::Save).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddLogicButton::Cancel).into()
            )),
            FocusTarget::Button(client::focus_manager::Control::Button(
                (AddLogicButton::Enforcement).into()
            )),
        ]
    );
    assert!(!targets[1].is_top_level_navigable());
}

#[test]
fn every_default_page_has_at_least_one_focus_target() {
    let pages = vec![
        IntroState::default().page_spec().focus_targets,
        LoginFormState::new().page_spec().focus_targets,
        RegisterFormState::new().page_spec().focus_targets,
        AdminState::default()
            .page_spec(&crate::common::app_state())
            .focus_targets,
        NonAdminState::default().page_spec().focus_targets,
        AddTablePageState::new("profile".to_string())
            .page_spec()
            .focus_targets,
        AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        )
        .page_spec()
        .focus_targets,
        AddValidationRulePageState::new("profile".to_string(), true, true)
            .page_spec()
            .focus_targets,
        AddValidationRulePickerPageState::new("profile".to_string())
            .page_spec()
            .focus_targets,
        AddValidationSetPageState::new("profile".to_string())
            .page_spec()
            .focus_targets,
        AddLogicPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        )
        .page_spec()
        .focus_targets,
    ];

    for targets in pages {
        assert_nonempty(&targets);
    }
}

#[test]
fn posting_templates_focus_form_then_preview_and_preserve_buffer_identity() {
    use client::{buffer::AppView, navigation::Router, pages::posting_templates::{state::PageState, widgets}};
    use common::proto::kompress::posting_templates::PostingTemplateDescription;
    let mut app = crate::common::app_state();
    let key = ("company".to_string(), 7);
    let description = PostingTemplateDescription { currency: "EUR".into(), ..Default::default() }.try_into().unwrap();
    app.posting_templates.pages.insert(key.clone(), PageState::new(description, Some("Europe/Bratislava")));
    assert_eq!(widgets::page_spec(&app, &key).focus_targets, vec![FocusTarget::Component(client::focus_manager::FORM_EDITOR)]);
    let money = || Some(common::proto::kompress::common::Money { amount: "0".into(), currency: "EUR".into() });
    let request = app.posting_templates.pages[&key].request(&key);
    let preview = client::pages::posting_templates::model::preview(common::proto::kompress::posting_templates::PostingTemplatePreview {
        currency: "EUR".into(), total_debit: money(), total_credit: money(), ..Default::default()
    }).unwrap();
    app.posting_templates.pages.get_mut(&key).unwrap().preview = Some((request, preview));
    assert_eq!(widgets::page_spec(&app, &key).focus_targets, vec![
        FocusTarget::Component(client::focus_manager::FORM_EDITOR), FocusTarget::Section(widgets::PREVIEW),
    ]);
    assert!(widgets::preview_focused(Some(&FocusTarget::SectionItem { section: widgets::PREVIEW, item: 0 })));
    let mut router = Router::new();
    let view = AppView::PostingTemplate { profile_name: key.0.clone(), template_id: key.1 };
    router.load(&view);
    assert_eq!(router.current_as_view(), view);
    router.load(&AppView::Intro);
    router.load(&view);
    assert_eq!(router.current.page_spec(&app).focus_targets, widgets::page_spec(&app, &key).focus_targets);
}

#[test]
fn posting_templates_list_focus_targets_match_rows() {
    use client::{buffer::AppView, navigation::Router, pages::posting_templates::state::{ListState, LIST_SECTION}};
    let mut app = crate::common::app_state();
    let profile = "profile".to_string();
    app.posting_templates.lists.insert(profile.clone(), ListState::new(vec![(7, "First".into()), (9, "Second".into())]));
    let mut router = Router::new();
    router.load(&AppView::PostingTemplates { profile_name: profile });
    let spec = router.current.page_spec(&app);
    assert_eq!(spec.focus_targets, vec![FocusTarget::Section(LIST_SECTION)]);
    assert_eq!(spec.section_item_count(LIST_SECTION), Some(2));
}
