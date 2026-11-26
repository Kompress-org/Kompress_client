use super::state::{Action, Key};
use crate::{
    focus_manager::{ClientPageSpec, FORM_EDITOR, FocusTarget},
    interaction::action::{KeybindAction, KeybindActionCommand, KeybindDefaults, ResolvedAction},
    pages::{accounting::report::ReportScroll, widgets::PageCanvasOutcome},
    state::app::state::AppState,
};
use tui_pages::canvas::{CanvasAction, CanvasFormEditorHost};

pub const PREVIEW: tui_pages::SectionId = tui_pages::SectionId(0);

pub fn page_spec(state: &AppState, key: &Key) -> ClientPageSpec {
    let mut spec = ClientPageSpec::new();
    if let Some(page) = state.posting_templates.pages.get(key) {
        spec = spec.target(FocusTarget::Component(FORM_EDITOR));
        if let Some((_, preview)) = &page.preview {
            spec = spec.section(PREVIEW, preview.document.rows.len());
        }
    }
    spec
}
pub fn editor_ref<'a>(
    state: &'a AppState,
    key: &Key,
    id: tui_pages::ComponentId,
) -> Option<&'a dyn CanvasFormEditorHost> {
    if id != FORM_EDITOR {
        return None;
    }
    state
        .posting_templates
        .pages
        .get(key)
        .map(|page| &page.editor as &dyn CanvasFormEditorHost)
}
pub fn editor<'a>(
    state: &'a mut AppState,
    key: &Key,
    id: tui_pages::ComponentId,
) -> Option<&'a mut dyn CanvasFormEditorHost> {
    if id != FORM_EDITOR {
        return None;
    }
    state
        .posting_templates
        .pages
        .get_mut(key)
        .map(|page| &mut page.editor as &mut dyn CanvasFormEditorHost)
}
pub fn preview_focused(focus: Option<&FocusTarget>) -> bool {
    matches!(focus, Some(FocusTarget::Section(section) | FocusTarget::SectionItem { section, .. }) if *section == PREVIEW)
}

/// The preview row at the top: the focused PREVIEW item, so the focus manager
/// moves through the rows.
pub fn preview_row(focus: Option<&FocusTarget>) -> usize {
    match focus {
        Some(FocusTarget::SectionItem { section: PREVIEW, item }) => *item,
        _ => 0,
    }
}

/// Sideways keys on the focused preview scroll its columns.
pub fn preview_action(
    state: &mut AppState,
    key: &Key,
    focus: Option<&FocusTarget>,
    action: &ResolvedAction,
) -> bool {
    if !preview_focused(focus) {
        return false;
    }
    let scroll = match action {
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Left)) => {
            ReportScroll::PreviousColumn
        }
        ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Right)) => {
            ReportScroll::NextColumn
        }
        _ => return false,
    };
    state
        .posting_templates
        .pages
        .get_mut(key)
        .and_then(|page| page.preview.as_mut())
        .is_some_and(|(_, preview)| preview.document.scroll(scroll))
}

pub fn canvas_action(
    state: &mut AppState,
    key: &Key,
    _focus: Option<&FocusTarget>,
    action: &CanvasAction,
) -> PageCanvasOutcome {
    let Some(page) = state.posting_templates.pages.get_mut(key) else {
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
            Some(Action::Revert)
        }
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::PickerToggle | KeybindActionCommand::PickerToggleCurrent,
        )) => Some(Action::PickField),
        _ => None,
    }
}
