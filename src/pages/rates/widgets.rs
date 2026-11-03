use crate::{
    focus_manager::{ClientPageSpec, FORM_EDITOR, FocusTarget},
    interaction::action::{KeybindAction, ResolvedAction},
    pages::widgets::PageCanvasOutcome,
    state::app::state::AppState,
};
use tui_pages::canvas::{CanvasAction, CanvasFormEditorHost};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Save,
    Cancel,
}

pub fn page_spec(state: &AppState, path: &str) -> ClientPageSpec {
    let mut spec = ClientPageSpec::new();
    if state.rate_choices.pages.contains_key(path) {
        spec = spec.target(FocusTarget::Component(FORM_EDITOR));
    }
    spec
}

pub fn editor_ref<'a>(
    state: &'a AppState,
    path: &str,
    id: tui_pages::ComponentId,
) -> Option<&'a dyn CanvasFormEditorHost> {
    if id != FORM_EDITOR {
        return None;
    }
    state
        .rate_choices
        .pages
        .get(path)
        .map(|page| &page.editor as &dyn CanvasFormEditorHost)
}

pub fn editor<'a>(
    state: &'a mut AppState,
    path: &str,
    id: tui_pages::ComponentId,
) -> Option<&'a mut dyn CanvasFormEditorHost> {
    if id != FORM_EDITOR {
        return None;
    }
    state
        .rate_choices
        .pages
        .get_mut(path)
        .map(|page| &mut page.editor as &mut dyn CanvasFormEditorHost)
}

pub fn canvas_action(state: &mut AppState, path: &str, action: &CanvasAction) -> PageCanvasOutcome {
    let Some(page) = state.rate_choices.pages.get_mut(path) else {
        return PageCanvasOutcome::Unhandled;
    };
    let outcome = page.editor.dispatch_canvas_action(action.clone());
    PageCanvasOutcome::Handled(crate::pages::widgets::focus_intent_from_canvas_dispatch(
        outcome,
    ))
}

pub fn page_action(action: &ResolvedAction) -> Option<Action> {
    match action {
        ResolvedAction::Keybind(KeybindAction::Save | KeybindAction::SaveAndNextEntry) => {
            Some(Action::Save)
        }
        ResolvedAction::Keybind(KeybindAction::Revert | KeybindAction::RevertAndPreviousEntry) => {
            Some(Action::Cancel)
        }
        _ => None,
    }
}
