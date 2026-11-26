use super::report::ReportScroll;
use super::state::{AccountingAction, FormMode};
use crate::focus_manager::FORM_EDITOR;
use crate::{
    focus_manager::ClientPageSpec,
    interaction::action::{KeybindAction, KeybindActionCommand, ResolvedAction},
    pages::widgets::PageCanvasOutcome,
    state::app::state::AppState,
};
use tui_pages::InteractionMovement;
use tui_pages::canvas::{CanvasAction, CanvasFormEditorHost};

pub fn editor_ref<'a>(
    state: &'a AppState,
    profile: &str,
    id: tui_pages::ComponentId,
) -> Option<&'a dyn CanvasFormEditorHost> {
    if id != FORM_EDITOR {
        return None;
    }
    state
        .accounting
        .pages
        .get(profile)
        .map(|page| &page.editor as &dyn CanvasFormEditorHost)
}

pub fn editor<'a>(
    state: &'a mut AppState,
    profile: &str,
    id: tui_pages::ComponentId,
) -> Option<&'a mut dyn CanvasFormEditorHost> {
    if id != FORM_EDITOR {
        return None;
    }
    state
        .accounting
        .pages
        .get_mut(profile)
        .map(|page| &mut page.editor as &mut dyn CanvasFormEditorHost)
}

pub fn page_spec(state: &AppState, profile: &str) -> ClientPageSpec {
    let spec = ClientPageSpec::new();
    if state.accounting.pages.contains_key(profile) {
        spec.target(crate::focus_manager::FocusTarget::Component(FORM_EDITOR))
    } else {
        spec
    }
}

pub fn canvas_action(
    state: &mut AppState,
    profile: &str,
    action: &CanvasAction,
) -> PageCanvasOutcome {
    let Some(page) = state.accounting.pages.get_mut(profile) else {
        return PageCanvasOutcome::Unhandled;
    };
    if let Some(review) = &mut page.review {
        let scroll = match action {
            CanvasAction::MoveUp => Some(ReportScroll::Row(InteractionMovement::Previous)),
            CanvasAction::MoveDown => Some(ReportScroll::Row(InteractionMovement::Next)),
            CanvasAction::MoveLeft => Some(ReportScroll::PreviousColumn),
            CanvasAction::MoveRight => Some(ReportScroll::NextColumn),
            _ => None,
        };
        if let Some(scroll) = scroll {
            review.document.scroll(scroll);
        }
        return PageCanvasOutcome::Handled(None);
    }
    let outcome = page.editor.dispatch_canvas_action(action.clone());
    PageCanvasOutcome::Handled(crate::pages::widgets::focus_intent_from_canvas_dispatch(
        outcome,
    ))
}

pub fn page_action(
    state: &AppState,
    profile: &str,
    action: &ResolvedAction,
) -> Option<AccountingAction> {
    let page = state.accounting.pages.get(profile)?;
    match action {
        ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => Some(AccountingAction::SaveAndQuit),
        ResolvedAction::Keybind(KeybindAction::Save | KeybindAction::SaveAndNextEntry) => {
            Some(AccountingAction::Save)
        }
        ResolvedAction::Keybind(KeybindAction::Revert | KeybindAction::RevertAndPreviousEntry) => {
            Some(AccountingAction::Revert)
        }
        ResolvedAction::Keybind(KeybindAction::PreviousEntry) => Some(AccountingAction::Previous),
        ResolvedAction::Keybind(KeybindAction::NextEntry) => Some(AccountingAction::Next),
        ResolvedAction::Keybind(KeybindAction::CommandLine(
            KeybindActionCommand::PickerToggle | KeybindActionCommand::PickerToggleCurrent,
        )) => Some(if page.mode == FormMode::Period {
            AccountingAction::Periods
        } else if page.mode == FormMode::CloseReview {
            AccountingAction::Menu
        } else {
            AccountingAction::PickField
        }),
        _ => None,
    }
}
