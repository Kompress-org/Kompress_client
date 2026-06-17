use crate::focus_manager::target::{KeyMode, ModeHint};
use crate::focus_manager::FocusTarget;
use crate::navigation::{Page, Router};
use crate::state::app::state::AppState;
use tui_pages::ModeId;
use tui_pages::canvas::AppMode;

/// Resolves the current editor mode across all page types.
/// This is the centralized page-matching function shared by both the
/// PageSpec path and the legacy InputOrchestrator context path.
pub(crate) fn current_editor_mode(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> AppMode {
    match &router.current {
        Page::Login(page) => page.editor.mode(),
        Page::Register(page) => page.editor.mode(),
        Page::AddTable(page) => page.editor.mode(),
        Page::AddValidation(page) => page.editor.mode(),
        Page::AddValidationSet(page) => page.editor.mode(),
        Page::AddValidationRule(page) => page.editor.mode(),
        Page::AddLogic(page) => page.input_mode(focus),
        Page::Import(page) => page.editor.mode(),
        Page::Export(page) => page.editor.mode(),
        Page::Form(path) => app_state
            .editor_for_path_ref(path)
            .map(|editor| editor.mode())
            .unwrap_or(AppMode::Nor),
        _ => AppMode::Nor,
    }
}

pub(crate) fn mode_stack_for_focus(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> Vec<ModeId> {
    let hint = focus
        .map(|target| target.mode_hint())
        .unwrap_or(ModeHint::Stack(&[KeyMode::General, KeyMode::Global]));

    match hint {
        ModeHint::Canvas(_suffix) => {
            tui_pages::canvas::modes_for_app_mode(current_editor_mode(focus, router, app_state))
        }
        ModeHint::Stack(modes) => modes
            .iter()
            .map(|mode| ModeId::owned(mode.as_str()))
            .collect(),
    }
}

pub(crate) fn accepts_text_input(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> bool {
    match focus {
        Some(FocusTarget::CommandBar)
        | Some(FocusTarget::FindFilePalette)
        | Some(FocusTarget::Picker)
        | Some(FocusTarget::SearchPalette) => true,
        Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_)) => {
            tui_pages::canvas::accepts_text_input(current_editor_mode(focus, router, app_state))
        }
        _ => false,
    }
}
