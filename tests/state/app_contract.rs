//! AppState editor and interaction contracts.

use crate::common::buffer_state;
use client::config::binds::config::Config;
use client::editor_instance::EditorInstanceId;
use client::pages::forms::{FieldDefinition, FormState};
use tui_pages::CompletionEntry;
use tui_pages::PaneId;
use tui_pages::canvas::DataProvider;
use tui_pages::canvas::{AppMode, FormEditor};

use crate::common::{app_state, config_with_bindings};

fn config() -> Config {
    config_with_bindings(|_| {})
}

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

fn form_state() -> FormState {
    FormState::new(
        "profile".to_string(),
        "table".to_string(),
        vec![field("name"), field("email")],
    )
}

#[test]
fn ensure_form_editor_creates_canonical_editor() {
    let mut state = app_state();
    state.ensure_form_editor("profile/table", &config(), form_state);

    assert!(state.editor_for_path_ref("profile/table").is_some());
    assert_eq!(
        state.editor_instance_for_path("profile/table"),
        EditorInstanceId::canonical("profile/table".to_string())
    );
}

#[test]
fn ensure_form_editor_does_not_replace_existing_editor() {
    let mut state = app_state();
    state.ensure_form_editor("profile/table", &config(), form_state);
    state
        .editor_for_path("profile/table")
        .unwrap()
        .data_provider_mut()
        .values[0] = "kept".to_string();

    state.ensure_form_editor("profile/table", &config(), || {
        let mut form = form_state();
        form.values[0] = "new".to_string();
        form
    });

    assert_eq!(
        state
            .editor_for_path_ref("profile/table")
            .unwrap()
            .data_provider()
            .values[0],
        "kept"
    );
}

#[test]
fn replace_form_editor_replaces_existing_editor() {
    let mut state = app_state();
    state.ensure_form_editor("profile/table", &config(), form_state);
    let mut replacement = form_state();
    replacement.values[0] = "replacement".to_string();

    state.replace_form_editor("profile/table", replacement);

    assert_eq!(
        state
            .editor_for_path_ref("profile/table")
            .unwrap()
            .data_provider()
            .values[0],
        "replacement"
    );
}

#[test]
fn active_pane_editor_instance_is_used_for_matching_path() {
    let mut state = app_state();
    let canonical = EditorInstanceId::canonical("profile/table".to_string());
    let pane = EditorInstanceId::for_pane("profile/table".to_string(), PaneId(9));
    state
        .form_editor
        .insert(canonical, FormEditor::new(form_state()));
    state
        .form_editor
        .insert(pane.clone(), FormEditor::new(form_state()));

    state.set_active_editor_instance(Some(pane.clone()));

    assert_eq!(state.editor_instance_for_path("profile/table"), pane);
    assert!(state.editor_for_path_ref("profile/table").is_some());
}

#[test]
fn active_editor_instance_for_different_path_is_ignored() {
    let mut state = app_state();
    let other = EditorInstanceId::for_pane("other/table".to_string(), PaneId(1));
    state
        .form_editor
        .insert(other.clone(), FormEditor::new(form_state()));
    state.set_active_editor_instance(Some(other));

    assert_eq!(
        state.editor_instance_for_path("profile/table"),
        EditorInstanceId::canonical("profile/table".to_string())
    );
    assert!(state.editor_for_path_ref("profile/table").is_none());
}

#[test]
fn clone_form_editor_instance_copies_form_state() {
    let mut state = app_state();
    let source = EditorInstanceId::canonical("profile/table".to_string());
    let destination = EditorInstanceId::for_pane("profile/table".to_string(), PaneId(2));
    let mut form = form_state();
    form.values[0] = "copied".to_string();
    state
        .form_editor
        .insert(source.clone(), FormEditor::new(form));

    assert!(state.clone_form_editor_instance(&source, &destination));
    assert_eq!(
        state
            .editor_for_instance_ref(&destination)
            .unwrap()
            .data_provider()
            .values[0],
        "copied"
    );
}

#[test]
fn form_draft_cache_restores_unsaved_row_without_switching_buffers() {
    let mut state = app_state();
    state.replace_form_editor("profile/table", form_state());

    {
        let form = state
            .form_state_for_path("profile/table")
            .expect("form should exist");
        form.total_count = 3;
        form.current_position = 2;
        form.values[0] = "row 2 saved".to_string();
        form.sync_baseline();
        form.set_field_value_with_mode(0, "row 2 unsaved".to_string(), true);
    }

    state.cache_form_draft_for_path("profile/table");
    assert!(state.has_form_drafts_for_path("profile/table"));
    assert_eq!(
        state.form_draft_positions_for_path("profile/table"),
        vec![2]
    );
    assert!(
        !state
            .form_state_for_path_ref("profile/table")
            .expect("form should exist")
            .has_unsaved_changes()
    );

    {
        let form = state
            .form_state_for_path("profile/table")
            .expect("form should exist");
        form.current_position = 3;
        form.values[0] = "row 3 saved".to_string();
        form.sync_baseline();
    }
    assert!(!state.apply_form_draft_for_current_row("profile/table"));
    assert_eq!(
        state
            .form_state_for_path_ref("profile/table")
            .expect("form should exist")
            .field_value(0),
        "row 3 saved"
    );

    {
        let form = state
            .form_state_for_path("profile/table")
            .expect("form should exist");
        form.current_position = 2;
        form.values[0] = "row 2 saved".to_string();
        form.sync_baseline();
    }
    assert!(state.apply_form_draft_for_current_row("profile/table"));
    let form = state
        .form_state_for_path_ref("profile/table")
        .expect("form should exist");
    assert_eq!(form.field_value(0), "row 2 unsaved");
    assert!(form.has_unsaved_changes());

    state.cache_form_draft_for_path("profile/table");
    {
        let form = state
            .form_state_for_path("profile/table")
            .expect("form should exist");
        form.current_position = 1;
        form.values[0] = "row 1 saved".to_string();
        form.sync_baseline();
        form.set_field_value_with_mode(0, "row 1 unsaved".to_string(), true);
    }
    state.cache_form_draft_for_path("profile/table");
    assert_eq!(
        state.form_draft_positions_for_path("profile/table"),
        vec![1, 2]
    );
}

#[test]
fn clone_form_editor_instance_returns_false_for_missing_source() {
    let mut state = app_state();
    let source = EditorInstanceId::canonical("missing/table".to_string());
    let destination = EditorInstanceId::for_pane("missing/table".to_string(), PaneId(2));

    assert!(!state.clone_form_editor_instance(&source, &destination));
}

#[test]
fn command_input_push_backspace_and_clear() {
    let mut state = app_state();

    state.interaction.command_input.push_char('a');
    state.interaction.command_input.push_char('b');
    assert_eq!(state.interaction.command_input.text(), "ab");

    state.interaction.command_input.backspace();
    assert_eq!(state.interaction.command_input.text(), "a");

    state.interaction.command_input.clear();
    assert_eq!(state.interaction.command_input.text(), "");
}

#[test]
fn completion_cycle_walks_the_commands_and_leaves_the_cursor_after_the_name() {
    let mut state = app_state();
    state.interaction.command_input.set_completions(vec![
        CompletionEntry::new("profile", ""),
        CompletionEntry::new("theme", ""),
    ]);

    assert!(state.interaction.command_input.completion_next());
    assert_eq!(state.interaction.command_input.text(), "profile");
    assert!(state.interaction.command_input.completion_next());
    assert_eq!(state.interaction.command_input.text(), "theme");
    // Wrapping stays inside the same candidates instead of descending into the
    // arguments of whichever entry was applied last.
    assert!(state.interaction.command_input.completion_next());
    assert_eq!(state.interaction.command_input.text(), "profile");

    // Typing continues from the end of the completed name.
    state.interaction.command_input.push_char(' ');
    state.interaction.command_input.push_char('x');
    assert_eq!(state.interaction.command_input.text(), "profile x");
}

#[test]
fn default_interaction_flags_are_clear() {
    let state = app_state();

    assert!(!state.interaction.should_exit);
    assert!(state.interaction.command_message.is_empty());
    assert!(state.interaction.data_menu.is_empty());
    assert!(state.interaction.keybinding_menu.is_none());
    assert!(state.pending_form_picker_selection.is_none());
    assert!(state.pending_table_structure_fetch.is_none());
    assert!(state.pending_validation_fetch.is_none());
}

#[test]
fn pending_fields_are_settable_and_clearable() {
    let mut state = app_state();
    state.pending_table_structure_fetch = Some(("profile".to_string(), "table".to_string()));
    state.pending_validation_fetch = Some((
        "profile".to_string(),
        "table".to_string(),
        "column".to_string(),
    ));
    state.interaction.should_exit = true;

    assert_eq!(
        state.pending_table_structure_fetch.as_ref().unwrap().1,
        "table"
    );
    assert_eq!(state.pending_validation_fetch.as_ref().unwrap().2, "column");
    assert!(state.interaction.should_exit);

    state.pending_table_structure_fetch = None;
    state.pending_validation_fetch = None;
    state.interaction.should_exit = false;

    assert!(state.pending_table_structure_fetch.is_none());
    assert!(state.pending_validation_fetch.is_none());
    assert!(!state.interaction.should_exit);
}

#[test]
fn canvas_edit_mode_helpers_use_current_view_path() {
    let mut state = app_state();
    state.ensure_form_editor("profile/table", &config(), form_state);
    state.set_current_view_table("profile".to_string(), "table".to_string());

    assert!(!state.is_canvas_edit_mode());
    state
        .editor_for_path("profile/table")
        .unwrap()
        .set_mode(AppMode::Ins);

    assert!(state.is_canvas_edit_mode());
    assert!(state.is_canvas_edit_mode_at("profile/table"));
}

#[test]
fn search_session_preserves_origin_and_picker_text_then_clears_on_finish() {
    use client::buffer::AppView;
    use client::focus_manager::ClientFocusManager;
    use client::navigation::{NavigationCoordinator, NavigationEvent, Router};
    use client::pages::forms::{picker, search};
    use client::picker::FormPickerSearchScope;

    let mut state = app_state();
    state.ensure_form_editor("profile/table", &config(), form_state);
    state
        .editor_for_path("profile/table")
        .unwrap()
        .data_provider_mut()
        .set_field_value(0, "saved original".to_string());
    let origin = AppView::Form("profile/table".to_string());
    let (mut buffer, mut pane_editors) = buffer_state(origin.clone());
    let mut router = Router::new();
    let mut focus = ClientFocusManager::default();
    search::open(
        &mut state,
        &mut buffer,
        &mut pane_editors,
        &mut router,
        &mut focus,
        "profile/table",
    );
    assert!(!search::active(&state));
    assert_eq!(
        state.interaction.command_message,
        "Save or revert unsaved changes first"
    );

    state
        .editor_for_path("profile/table")
        .unwrap()
        .data_provider_mut()
        .sync_baseline();
    search::open(
        &mut state,
        &mut buffer,
        &mut pane_editors,
        &mut router,
        &mut focus,
        "profile/table",
    );
    assert!(search::active(&state));
    assert_eq!(buffer.history.len(), 2);
    let search_view = state.form_search.as_ref().unwrap().view.clone();
    state
        .editor_for_path("profile/table")
        .unwrap()
        .data_provider_mut()
        .set_field_value(0, "filter value".to_string());
    let form = state.form_state_for_path_ref("profile/table").unwrap();
    let mut menu = picker::build_form_picker(
        "profile/table",
        form,
        FormPickerSearchScope::CurrentTable,
        None,
    );
    menu.input_mut().set_text("extra text");
    search::remember_picker(&mut state, &menu);
    NavigationCoordinator::navigate(
        NavigationEvent::PreviousBuffer,
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    state.set_active_editor_instance(pane_editors.active(&buffer).cloned());
    assert!(!search::active(&state));
    assert_eq!(
        state
            .form_state_for_path_ref("profile/table")
            .unwrap()
            .values[0],
        "saved original"
    );
    NavigationCoordinator::navigate(
        NavigationEvent::NextBuffer,
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    state.set_active_editor_instance(pane_editors.active(&buffer).cloned());
    assert!(search::active(&state));
    assert_eq!(
        state
            .form_state_for_path_ref("profile/table")
            .unwrap()
            .values[0],
        "filter value"
    );
    search::open(
        &mut state,
        &mut buffer,
        &mut pane_editors,
        &mut router,
        &mut focus,
        "profile/table",
    );
    assert_eq!(buffer.get_active_view(), Some(&search_view));
    assert_eq!(buffer.history.len(), 2);
    assert_eq!(
        state.form_search.as_ref().unwrap().picker_text,
        "extra text"
    );
    assert_eq!(
        state
            .form_state_for_path_ref("profile/table")
            .unwrap()
            .values[0],
        "filter value"
    );
    assert!(
        client::pages::forms::logic::build_save_request(&mut state, "profile/table")
            .unwrap()
            .is_none()
    );
    state.cache_form_draft_for_path("profile/table");
    assert!(
        state
            .form_draft_positions_for_path("profile/table")
            .is_empty()
    );

    search::finish(
        &mut state,
        &mut buffer,
        &mut pane_editors,
        &mut router,
        &mut focus,
    );
    assert!(state.form_search.is_none());
    assert_eq!(buffer.history, vec![origin.clone()]);
    assert_eq!(buffer.get_active_view(), Some(&origin));
    assert_eq!(state.form_editor.len(), 1);
    let original = state.form_state_for_path_ref("profile/table").unwrap();
    assert_eq!(original.values[0], "saved original");
    assert!(!original.has_unsaved_changes());

    search::open(
        &mut state,
        &mut buffer,
        &mut pane_editors,
        &mut router,
        &mut focus,
        "profile/table",
    );
    assert!(state.form_search.as_ref().unwrap().picker_text.is_empty());
    assert_eq!(
        state
            .form_state_for_path_ref("profile/table")
            .unwrap()
            .values,
        vec!["", ""]
    );

    let close = client::pages::forms::logic::handle_form_action(
        &client::interaction::action::ResolvedAction::Keybind(
            client::interaction::action::KeybindAction::Buffer(
                client::interaction::action::KeybindActionBuffer::CloseBuffer,
            ),
        ),
        "profile/table",
        &state,
    );
    assert!(matches!(
        close.app_action(),
        Some(client::executor::action::AppAction::CloseCurrentBuffer)
    ));
    let escape = client::pages::forms::logic::handle_form_action(
        &client::interaction::action::ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
        "profile/table",
        &state,
    );
    assert_eq!(escape.routing, tui_pages::ActionRouting::Continue);
    NavigationCoordinator::navigate(
        NavigationEvent::CloseBuffer,
        &mut router,
        &mut buffer,
        &mut pane_editors,
        &crate::common::app_state(),
    );
    state.set_active_editor_instance(pane_editors.active(&buffer).cloned());
    search::discard(&mut state);
    assert_eq!(buffer.get_active_view(), Some(&origin));
    assert!(state.form_search.is_none());
    assert_eq!(
        state
            .form_state_for_path_ref("profile/table")
            .unwrap()
            .values[0],
        "saved original"
    );
}

use crate::common::PageOutcomeExt as _;
