use crate::focus_manager::{FORM_EDITOR, GRID_INPUT};
use crate::interaction::action::{KeybindAction, KeybindActionCommand, ResolvedAction};
use crate::pages::widgets::PageCanvasOutcome;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use tui_pages::canvas::{CanvasAction, CanvasFormEditorHost, CanvasTextInputHost};

pub fn canvas_form_editor_ref<'a>(
    app_state: &'a AppState,
    path: &str,
    id: tui_pages::ComponentId,
) -> Option<&'a dyn CanvasFormEditorHost> {
    if id != FORM_EDITOR || app_state.form_grid_for_path_ref(path).is_some() {
        return None;
    }
    app_state
        .editor_for_path_ref(path)
        .map(|editor| editor as &dyn CanvasFormEditorHost)
}

pub fn canvas_form_editor<'a>(
    app_state: &'a mut AppState,
    path: &str,
    id: tui_pages::ComponentId,
) -> Option<&'a mut dyn CanvasFormEditorHost> {
    if id != FORM_EDITOR || app_state.form_grid_for_path_ref(path).is_some() {
        return None;
    }
    app_state
        .editor_for_path(path)
        .map(|editor| editor as &mut dyn CanvasFormEditorHost)
}

pub fn canvas_textinput_ref<'a>(
    app_state: &'a AppState,
    path: &str,
    focus_index: tui_pages::ComponentId,
) -> Option<&'a dyn CanvasTextInputHost> {
    if focus_index != GRID_INPUT {
        return None;
    }
    app_state
        .form_grid_for_path_ref(path)
        .map(|grid| &grid.cell_input as &dyn CanvasTextInputHost)
}

pub fn canvas_textinput<'a>(
    app_state: &'a mut AppState,
    path: &str,
    focus_index: tui_pages::ComponentId,
) -> Option<&'a mut dyn CanvasTextInputHost> {
    if focus_index != GRID_INPUT {
        return None;
    }
    app_state
        .form_grid_for_path(path)
        .map(|grid| &mut grid.cell_input as &mut dyn CanvasTextInputHost)
}

pub fn canvas_textinput_entered_ref<'a>(
    app_state: &'a AppState,
    path: &str,
    focus_index: tui_pages::ComponentId,
) -> Option<&'a bool> {
    if focus_index != GRID_INPUT {
        return None;
    }
    app_state
        .form_grid_for_path_ref(path)
        .map(|grid| &grid.editing)
}

pub fn canvas_textinput_entered<'a>(
    app_state: &'a mut AppState,
    path: &str,
    focus_index: tui_pages::ComponentId,
) -> Option<&'a mut bool> {
    if focus_index != GRID_INPUT {
        return None;
    }
    app_state
        .form_grid_for_path(path)
        .map(|grid| &mut grid.editing)
}

pub fn handle_canvas_action(
    app_state: &mut AppState,
    grpc: &mut GrpcClient,
    path: &str,
    action: &CanvasAction,
) -> PageCanvasOutcome {
    if let Some(grid) = app_state.form_grid_for_path(path) {
        grid.handle_canvas_action(action);
        return PageCanvasOutcome::Handled(None);
    }

    let Some(outcome) = app_state
        .editor_for_path(path)
        .map(|editor| editor.dispatch_canvas_action(action.clone()))
    else {
        return PageCanvasOutcome::Unhandled;
    };

    crate::pages::forms::logic::handle_canvas_side_effects(app_state, grpc, path, action);
    PageCanvasOutcome::Handled(crate::pages::widgets::focus_intent_from_canvas_dispatch(
        outcome,
    ))
}

pub fn page_spec(app_state: &AppState, path: &str) -> crate::focus_manager::ClientPageSpec {
    let spec = crate::focus_manager::ClientPageSpec::new();
    if app_state.form_grid_for_path_ref(path).is_some() {
        spec.target(crate::focus_manager::FocusTarget::Component(GRID_INPUT))
    } else if app_state.editor_for_path_ref(path).is_some() {
        spec.target(crate::focus_manager::FocusTarget::Component(FORM_EDITOR))
    } else {
        spec
    }
}

pub fn toggle_grid(app_state: &mut AppState, grpc: &mut GrpcClient, path: &str) {
    if app_state
        .form_state_for_path_ref(path)
        .is_some_and(|form| form.is_search)
    {
        return;
    }
    match app_state.toggle_form_grid(path, grpc) {
        Ok(true) => {
            app_state.interaction.command_message =
                "Grid opened; edit cells with i, then Space+G returns to the form".to_string();
        }
        Ok(false) => {
            app_state.interaction.command_message =
                "Selected grid row moved to the form; save it there".to_string();
        }
        Err(error) => {
            app_state.interaction.command_message = format!("Failed to open table grid: {error:#}");
        }
    }
}

pub fn blocks_form_action(app_state: &AppState, path: &str, action: &ResolvedAction) -> bool {
    app_state.form_grid_for_path_ref(path).is_some()
        && matches!(
            action,
            ResolvedAction::Keybind(
                KeybindAction::Save
                    | KeybindAction::SaveAndNextEntry
                    | KeybindAction::SaveAndQuit
                    | KeybindAction::Revert
                    | KeybindAction::RevertAndPreviousEntry
                    | KeybindAction::NextEntry
                    | KeybindAction::PreviousEntry
                    | KeybindAction::DeleteEntry
                    | KeybindAction::ArchiveEntry
                    | KeybindAction::GoToDefinition
                    | KeybindAction::CommandLine(
                        KeybindActionCommand::PickerToggle
                            | KeybindActionCommand::PickerToggleCurrent
                            | KeybindActionCommand::FormSearch
                            | KeybindActionCommand::FormFilter
                    )
            )
        )
}

/// Expose completion bindings only while the company suggestions can accept them.
pub fn company_completion_modes(app: &AppState, path: &str) -> Vec<tui_pages::ModeId> {
    use tui_pages::canvas::{AppMode, DataProvider};
    if app.form_grid_for_path_ref(path).is_some() {
        return Vec::new();
    }
    let Some(editor) = app.editor_for_path_ref(path) else {
        return Vec::new();
    };
    let field = editor.current_field();
    if editor.mode() != AppMode::Ins
        || !editor.is_suggestions_open()
        || !super::companies::is_company_field(editor.data_provider(), field)
    {
        return Vec::new();
    }
    let mut modes = Vec::new();
    if editor.cursor_position() == editor.data_provider().field_value(field).chars().count() {
        modes.push(tui_pages::ModeId::borrowed("company_completion_end"));
    }
    modes.push(tui_pages::ModeId::borrowed("company_completion"));
    modes
}

pub fn accept_company_completion(app: &mut AppState, path: &str) {
    if company_completion_modes(app, path).is_empty() {
        return;
    }
    let changed_field = app.editor_for_path(path).and_then(|editor| {
        let field = editor.current_field();
        editor.apply_suggestion().map(|_| field)
    });
    if let Some(field) = changed_field {
        super::logic::handle_form_content_changed(app, path, field);
    }
}
