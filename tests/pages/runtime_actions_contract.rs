//! Page runtime action matrix contracts.

use client::buffer::AppView;
use client::buffer::{DocumentArchiveEntry, PrintPreviewData};
use client::executor::action::AppAction;
use client::executor::handler::ActionHandler;
use client::focus_manager::{FocusIntent, FocusTarget};
use client::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, KeybindDefaults, ResolvedAction,
};
use client::pages::add_logic::state::{AddLogicPageState, AddLogicSection};
use client::pages::add_table::data::{AddTableStep, ColumnDefinition};
use client::pages::add_table::state::{AddTablePageState, AddTableSection};
use client::pages::add_validation::state::{
    ADD_VALIDATION_COLUMNS_SECTION, AddValidationPageState,
};
use client::pages::add_validation_rule::state::{
    ADD_RULE_GUIDE_SECTION, AddValidationRulePageState,
};
use client::pages::add_validation_set::state::{
    ADD_VALIDATION_SET_SETS_SECTION, AddValidationSetButton, AddValidationSetPageState,
};
use client::pages::forms::logic::{handle_form_action, handle_form_action_with_unsaved_state};
use client::pages::print::state::{PrintPreviewButton, PrintPreviewState};
use client::ui::handlers::context::DialogPurpose;

use crate::common::app_state;

fn select_action() -> ResolvedAction {
    ResolvedAction::Intent(tui_pages::InteractionIntent::Select)
}

#[tokio::test]
async fn non_admin_refresh_runs_once_per_open_even_after_failure() {
    use client::navigation::{NavigationCoordinator, NavigationEvent, Page, Router};
    use client::services::grpc_client::GrpcClient;
    use client::ui::handlers::page_loaders::process_page_loaders;

    let mut state = app_state();
    let config = crate::common::config_with_bindings(|_| {});
    let (mut buffer, mut pane_editors) = crate::common::buffer_state(AppView::Intro);
    let mut router = Router::new();
    let mut focus = client::focus_manager::ClientFocusManager::new();
    let channel = tonic::transport::Endpoint::from_static("http://127.0.0.1:9")
        .connect_lazy();
    let mut grpc = GrpcClient::from_channel(channel).unwrap();
    let mut previous_profile = None;
    let mut previous_table = None;

    for _ in 0..2 {
        NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(AppView::NonAdmin),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &state,
        );
        let Page::NonAdmin(page) = &mut router.current else {
            panic!("expected the non-admin panel");
        };
        page.set_profiles(vec!["books".into(), "billing".into()]);
        page.profile_list_state.select(Some(1));

        for first_tick in [true, false] {
            state.interaction.command_message = "unchanged".into();
            let outcome = process_page_loaders(
                &mut grpc,
                &mut state,
                &config,
                &mut focus,
                &mut router,
                &mut buffer,
                &mut pane_editors,
                &mut previous_profile,
                &mut previous_table,
                1,
            )
            .await
            .unwrap();

            assert_eq!(outcome.needs_redraw, first_tick);
            if first_tick {
                assert!(state.interaction.command_message
                    .contains("Error refreshing non-admin data"));
            } else {
                assert_eq!(state.interaction.command_message, "unchanged");
            }
            let Page::NonAdmin(page) = &router.current else {
                panic!("expected the non-admin panel");
            };
            assert_eq!(page.get_selected_index(), Some(1));
        }

        NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(AppView::Intro),
            &mut router,
            &mut buffer,
            &mut pane_editors,
            &state,
        );
    }
}

fn archive_entry(
    template_name: &str,
    document_run_id: i64,
    snapshot_id: i64,
    updated_at: &str,
) -> DocumentArchiveEntry {
    DocumentArchiveEntry {
        snapshot_id,
        document_run_id,
        schema_id: None,
        source_records: Vec::new(),
        template_name: Some(template_name.to_string()),
        template_kind: Some("Text".to_string()),
        template_path: Some(format!("/templates/{template_name}.txt")),
        data_json: format!(r#"{{"run":{document_run_id}}}"#),
        change_kind: common::proto::kompress::document_data::DocumentDataChangeKind::Generated,
        version_number: 1,
        document_version: 1,
        draft_version: Some(1),
        updated_at: updated_at.to_string(),
    }
}

#[test]
fn form_action_mapping_produces_expected_app_actions() {
    let path = "profile/table";
    let state = app_state();

    assert!(matches!(
        handle_form_action(&ResolvedAction::Keybind(KeybindAction::Save), path, &state).app_action(),
        Some(AppAction::FormSave { path: p }) if p == path
    ));
    assert!(matches!(
        handle_form_action(&ResolvedAction::Keybind(KeybindAction::SaveAndNextEntry), path, &state).app_action(),
        Some(AppAction::FormSaveAndChangePosition { path: p, delta: 1 }) if p == path
    ));
    assert!(matches!(
        handle_form_action(&ResolvedAction::Keybind(KeybindAction::Revert), path, &state).app_action(),
        Some(AppAction::FormRevert { path: p }) if p == path
    ));
    assert!(matches!(
        handle_form_action(&ResolvedAction::Keybind(KeybindAction::RevertAndPreviousEntry), path, &state).app_action(),
        Some(AppAction::FormRevertAndChangePosition { path: p, delta: -1 }) if p == path
    ));
    assert!(matches!(
        handle_form_action(&ResolvedAction::Keybind(KeybindAction::NextEntry), path, &state).app_action(),
        Some(AppAction::FormChangePosition { path: p, delta: 1 }) if p == path
    ));
    assert!(matches!(
        handle_form_action(&ResolvedAction::Keybind(KeybindAction::PreviousEntry), path, &state)
            .app_action(),
        Some(AppAction::FormChangePosition { path: p, delta: -1 }) if p == path
    ));
}

#[test]
fn documents_archive_opens_latest_document_preview() {
    let page = PrintPreviewState::new(PrintPreviewData::document_archive(vec![
        archive_entry("invoice", 10, 100, "2026-01-01T00:00:00Z"),
        archive_entry("invoice", 11, 101, "2026-02-01T00:00:00Z"),
        archive_entry("receipt", 20, 200, "2026-01-15T00:00:00Z"),
    ]));

    assert_eq!(page.data.document_run_id, 11);
    assert_eq!(page.data.data_json, r#"{"run":11}"#);
    assert!(!page.is_archive_index());
    assert_eq!(
        AppView::PrintPreview {
            data: page.data.clone()
        }
        .display_name(),
        "Documents"
    );
    assert_eq!(
        page.page_spec().focus_targets,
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
fn form_action_mapping_ignores_unrelated_actions() {
    let result = handle_form_action(
        &ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Next)),
        "profile/table",
        &app_state(),
    );

    assert!(result.app_action().is_none());
    assert!(result.focus_intent().is_none());
}

#[test]
fn form_close_buffer_with_unsaved_changes_requests_protected_close() {
    let result = handle_form_action_with_unsaved_state(
        &ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)),
        "profile/table",
        true,
    );

    let Some(AppAction::ShowDialog {
        buttons, purpose, ..
    }) = result.app_action()
    else {
        panic!("dirty form close should request a confirmation dialog");
    };
    assert_eq!(purpose, DialogPurpose::ConfirmCloseUnsavedBuffer);
    assert_eq!(
        buttons,
        vec![client::tr!("common-cancel"), client::tr!("common-discard")]
    );
}

#[test]
fn form_close_buffer_without_unsaved_changes_closes_current_buffer() {
    let result = handle_form_action_with_unsaved_state(
        &ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)),
        "profile/table",
        false,
    );

    assert!(matches!(
        result.app_action(),
        Some(AppAction::CloseCurrentBuffer)
    ));
}

#[test]
fn add_table_selecting_columns_section_defers_to_declared_count() {
    let mut page = AddTablePageState::new("profile".to_string());
    page.state_mut().columns.push(ColumnDefinition {
        link_mode: common::proto::kompress::table_definition::LinkMode::Lookup,
        quantity_ledger: false,
        name: "name".to_string(),
        data_type: "text".to_string(),
        indexed: false,
        money_mode: client::pages::add_table::data::MoneyMode::Exact,
        currency: String::new(),
        selected: false,
        required: false,
        conversion: None,
        ledger_postings: Vec::new(),
    });
    let result = page
        .handle_action(
            &app_state(),
            &FocusTarget::Section(AddTableSection::Columns.id()),
            &select_action(),
        )
        .unwrap();

    assert_eq!(result.routing, tui_pages::ActionRouting::Continue);
    assert!(result.effects.is_empty());
    assert_eq!(
        page.page_spec()
            .section_item_count(AddTableSection::Columns.id()),
        Some(page.state().columns.len())
    );
}

#[test]
fn add_table_selecting_preview_defers_to_declared_display_candidates() {
    let mut page = AddTablePageState::new("profile".to_string());
    page.state_mut().step = AddTableStep::Options;
    page.state_mut().columns.push(ColumnDefinition {
        link_mode: common::proto::kompress::table_definition::LinkMode::Lookup,
        quantity_ledger: false,
        name: "name".to_string(),
        data_type: "text".to_string(),
        indexed: false,
        money_mode: client::pages::add_table::data::MoneyMode::Exact,
        currency: String::new(),
        selected: false,
        required: false,
        conversion: None,
        ledger_postings: Vec::new(),
    });

    let result = page
        .handle_action(
            &app_state(),
            &FocusTarget::Section(AddTableSection::Preview.id()),
            &select_action(),
        )
        .unwrap();

    assert_eq!(result.routing, tui_pages::ActionRouting::Continue);
    assert!(result.effects.is_empty());
    assert_eq!(
        page.page_spec()
            .section_item_count(AddTableSection::Preview.id()),
        Some(page.state().row_display_candidate_count())
    );
}

#[test]
fn add_table_selecting_preview_item_changes_display_columns() {
    let mut page = AddTablePageState::new("profile".to_string());
    page.state_mut().step = AddTableStep::Options;
    page.state_mut().columns.push(ColumnDefinition {
        link_mode: common::proto::kompress::table_definition::LinkMode::Lookup,
        quantity_ledger: false,
        name: "name".to_string(),
        data_type: "text".to_string(),
        indexed: false,
        money_mode: client::pages::add_table::data::MoneyMode::Exact,
        currency: String::new(),
        selected: false,
        required: false,
        conversion: None,
        ledger_postings: Vec::new(),
    });

    page.handle_action(
        &app_state(),
        &FocusTarget::SectionItem {
            section: AddTableSection::Preview.id(),
            item: 1,
        },
        &select_action(),
    )
    .unwrap();

    assert_eq!(page.state().row_display_columns, ["name"]);
    assert!(page.state().has_unsaved_changes);
}

#[test]
fn add_table_revert_closes_current_buffer() {
    let mut page = AddTablePageState::new("profile".to_string());
    let result = page
        .handle_action(
            &app_state(),
            &FocusTarget::Button(client::focus_manager::Control::Button(
                client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
            )),
            &ResolvedAction::Keybind(KeybindAction::Revert),
        )
        .unwrap();

    assert!(matches!(
        result.app_action(),
        Some(AppAction::CloseCurrentBuffer)
    ));
}

#[test]
fn add_validation_picker_toggle_and_picker_select_emit_library_actions() {
    let mut page = AddValidationPageState::new(
        "profile".to_string(),
        1,
        "table".to_string(),
        "column".to_string(),
    );

    let toggle = page
        .handle_action(
            &app_state(),
            &FocusTarget::Button(client::focus_manager::Control::Button(
                client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
            )),
            &ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggle,
            )),
        )
        .unwrap();
    assert!(matches!(
        toggle.app_action(),
        Some(AppAction::ToggleAddValidationLibrarySearch)
    ));

    let select = page
        .handle_action(
            &app_state(),
            &FocusTarget::Overlay(client::focus_manager::Control::Picker),
            &select_action(),
        )
        .unwrap();
    assert!(matches!(
        select.app_action(),
        Some(AppAction::SelectAddValidationLibrarySearchResult)
    ));
}

#[test]
fn add_validation_column_section_select_focuses_selected_column() {
    let mut page = AddValidationPageState::new(
        "profile".to_string(),
        1,
        "table".to_string(),
        "column".to_string(),
    );
    page.state.table_columns = vec![
        "first".to_string(),
        "second".to_string(),
        "third".to_string(),
    ];
    page.select_column(2);

    let result = page
        .handle_action(
            &app_state(),
            &FocusTarget::Section(ADD_VALIDATION_COLUMNS_SECTION),
            &select_action(),
        )
        .unwrap();

    assert!(matches!(
        result.focus_intent(),
        Some(FocusIntent::Set(FocusTarget::SectionItem {
            section,
            item: 2,
        })) if section == ADD_VALIDATION_COLUMNS_SECTION
    ));
}

#[test]
fn add_validation_escape_from_column_item_leaves_section() {
    let mut page = AddValidationPageState::new(
        "profile".to_string(),
        1,
        "table".to_string(),
        "column".to_string(),
    );

    let result = page
        .handle_action(
            &app_state(),
            &FocusTarget::SectionItem {
                section: ADD_VALIDATION_COLUMNS_SECTION,
                item: 0,
            },
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
        )
        .unwrap();

    assert!(matches!(
        result.focus_intent(),
        Some(FocusIntent::LeaveSection)
    ));
}

#[test]
fn add_validation_rule_guide_section_select_defers_to_declared_count() {
    let mut page = AddValidationRulePageState::new("profile".to_string(), false, false);
    let result = page
        .handle_action(
            &app_state(),
            &FocusTarget::Section(ADD_RULE_GUIDE_SECTION),
            &select_action(),
        )
        .unwrap();

    assert_eq!(result.routing, tui_pages::ActionRouting::Continue);
    assert!(result.effects.is_empty());
    assert!(
        page.page_spec()
            .section_item_count(ADD_RULE_GUIDE_SECTION)
            .is_some_and(|count| count > 0)
    );
}

#[test]
fn add_validation_set_picker_toggle_and_picker_select_emit_library_actions() {
    let mut page = AddValidationSetPageState::new("profile".to_string());

    let toggle = page
        .handle_action(
            &app_state(),
            &FocusTarget::Button(client::focus_manager::Control::Button(
                client::focus_manager::PageButton::Login(client::pages::login::LoginButton::Login),
            )),
            &ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggle,
            )),
        )
        .unwrap();
    assert!(matches!(
        toggle.app_action(),
        Some(AppAction::ToggleAddValidationSetLibrarySearch)
    ));

    let select = page
        .handle_action(
            &app_state(),
            &FocusTarget::Overlay(client::focus_manager::Control::Picker),
            &select_action(),
        )
        .unwrap();
    assert!(matches!(
        select.app_action(),
        Some(AppAction::SelectAddValidationSetLibrarySearchResult)
    ));
}

#[test]
fn add_validation_set_new_set_registers_focus_and_cancel_returns_to_library() {
    let mut page = AddValidationSetPageState::new("profile".to_string());

    let new_set = page
        .handle_button(AddValidationSetButton::NewSet.into())
        .unwrap();
    assert!(matches!(
        new_set.focus_intent(),
        Some(FocusIntent::RegisterPageSpec { target: None, .. })
    ));

    let cancel = page
        .handle_button(AddValidationSetButton::Cancel.into())
        .unwrap();
    assert!(matches!(
        cancel.focus_intent(),
        Some(FocusIntent::RegisterPageSpec {
            target: Some(FocusTarget::SectionItem {
                section: ADD_VALIDATION_SET_SETS_SECTION,
                ..
            }),
            ..
        })
    ));
}

#[test]
fn add_logic_selecting_script_preview_enters_internal_script_editor() {
    let mut page = AddLogicPageState::new(
        "profile".to_string(),
        1,
        "table".to_string(),
        "column".to_string(),
    );

    let result = page
        .handle_action(
            &app_state(),
            &FocusTarget::Section(AddLogicSection::ScriptPreview.id()),
            &select_action(),
        )
        .unwrap();

    assert!(matches!(
        result.focus_intent(),
        Some(FocusIntent::Set(tui_pages::FocusTarget::InternalComponent(
            _
        )))
    ));
}

use crate::common::PageOutcomeExt as _;

#[test]
fn grid_blocks_server_operations_but_preserves_workspace_actions() {
    use client::interaction::action::KeybindActionPane;
    use client::pages::forms::{FormState, grid::FormGridState};
    let mut state = app_state();
    let path = "books/entries";
    let form = FormState::new("books".into(), "entries".into(), Vec::new());
    let grid = FormGridState::from_response(&form, Default::default());
    state
        .form_grids
        .insert(state.editor_instance_for_path(path), grid);
    for action in [
        KeybindAction::Buffer(KeybindActionBuffer::NextBuffer),
        KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer),
        KeybindAction::Pane(KeybindActionPane::FocusNextPane),
        KeybindAction::ToggleSidebar,
        KeybindAction::CommandLine(KeybindActionCommand::EnterCommandMode),
    ] {
        assert!(!client::pages::forms::widgets::blocks_form_action(
            &state,
            path,
            &ResolvedAction::Keybind(action)
        ));
    }
    assert!(client::pages::forms::widgets::blocks_form_action(
        &state,
        path,
        &ResolvedAction::Keybind(KeybindAction::Save)
    ));
}
