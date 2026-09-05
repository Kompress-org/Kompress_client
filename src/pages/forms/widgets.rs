use crate::focus_manager::{FocusTarget, Focusable};
use crate::interaction::action::{KeybindAction, KeybindActionBuffer, ResolvedAction};
use crate::pages::widgets::PageCanvasOutcome;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use tui_pages::canvas::{CanvasAction, CanvasFormEditorHost, CanvasTextInputHost};

pub fn canvas_form_editor_ref<'a>(
    app_state: &'a AppState,
    path: &str,
    id: usize,
) -> Option<&'a dyn CanvasFormEditorHost> {
    if id != 0 || app_state.form_grid_for_path_ref(path).is_some() {
        return None;
    }
    app_state
        .editor_for_path_ref(path)
        .map(|editor| editor as &dyn CanvasFormEditorHost)
}

pub fn canvas_form_editor<'a>(
    app_state: &'a mut AppState,
    path: &str,
    id: usize,
) -> Option<&'a mut dyn CanvasFormEditorHost> {
    if id != 0 || app_state.form_grid_for_path_ref(path).is_some() {
        return None;
    }
    app_state
        .editor_for_path(path)
        .map(|editor| editor as &mut dyn CanvasFormEditorHost)
}

pub fn canvas_textinput_ref<'a>(
    app_state: &'a AppState,
    path: &str,
    focus_index: usize,
) -> Option<&'a dyn CanvasTextInputHost> {
    if focus_index != 0 {
        return None;
    }
    app_state
        .form_grid_for_path_ref(path)
        .map(|grid| &grid.cell_input as &dyn CanvasTextInputHost)
}

pub fn canvas_textinput<'a>(
    app_state: &'a mut AppState,
    path: &str,
    focus_index: usize,
) -> Option<&'a mut dyn CanvasTextInputHost> {
    if focus_index != 0 {
        return None;
    }
    app_state
        .form_grid_for_path(path)
        .map(|grid| &mut grid.cell_input as &mut dyn CanvasTextInputHost)
}

pub fn canvas_textinput_entered_ref<'a>(
    app_state: &'a AppState,
    path: &str,
    focus_index: usize,
) -> Option<&'a bool> {
    if focus_index != 0 {
        return None;
    }
    app_state
        .form_grid_for_path_ref(path)
        .map(|grid| &grid.editing)
}

pub fn canvas_textinput_entered<'a>(
    app_state: &'a mut AppState,
    path: &str,
    focus_index: usize,
) -> Option<&'a mut bool> {
    if focus_index != 0 {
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

pub fn focus_targets(app_state: &AppState, path: &str) -> Vec<FocusTarget> {
    if app_state.form_grid_for_path_ref(path).is_some() {
        return vec![FocusTarget::CanvasField(0)];
    }
    app_state
        .editor_for_path_ref(path)
        .map(|editor| editor.data_provider().focus_targets())
        .unwrap_or_default()
}

pub fn toggle_grid(app_state: &mut AppState, grpc: &mut GrpcClient, path: &str) {
    if app_state.form_state_for_path_ref(path).is_some_and(|form| form.is_search) { return; }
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
        && !matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer))
        )
}
