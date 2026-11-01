use crate::focus_manager::FocusTarget;
use crate::focus_manager::target::{KeyMode, ModeHint};
use crate::navigation::Router;
use crate::pages::intro::IntroButton;
use crate::state::app::state::AppState;
use tui_pages::ModeId;

/// Resolves the current editor mode across all page types.
/// This is the centralized mode resolver used by the PageSpec path.
pub(crate) fn current_editor_mode(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> tui_pages::canvas::AppMode {
    crate::pages::widgets::active_canvas_editor_mode(&router.current, app_state, focus)
}

pub(crate) fn mode_stack_for_focus(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> Vec<ModeId> {
    if matches!(
        focus,
        Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))
    ) && app_state
        .carry_picker
        .as_ref()
        .is_some_and(|carry| !carry.accepts_query())
    {
        return if crate::pages::forms::search::active(app_state) {
            vec![ModeId::borrowed("form_search"), ModeId::borrowed("carry")]
        } else {
            vec![ModeId::borrowed("carry")]
        };
    }
    let hint = focus
        .map(|target| crate::focus_manager::target::mode_hint(&target))
        .unwrap_or(ModeHint::Stack(&[KeyMode::General, KeyMode::Global]));

    let mut modes = match hint {
        ModeHint::Canvas(_suffix) => {
            crate::pages::widgets::canvas_mode_stack(&router.current, app_state, focus)
        }
        ModeHint::Stack(modes) => modes
            .iter()
            .map(|mode| ModeId::owned(mode.as_str()))
            .collect(),
    };
    if matches!(&router.current, crate::navigation::Page::Intro(_))
        && (focus.is_none()
            || matches!(
                focus,
                Some(FocusTarget::Button(crate::focus_manager::Control::Button(index))) if *index == IntroButton::Continue.into()
            ))
    {
        modes.insert(0, ModeId::borrowed(KeyMode::Intro.as_str()));
    }
    if focus.is_some_and(FocusTarget::is_canvas)
        && let crate::navigation::Page::Form(path) = &router.current
    {
        modes.splice(
            0..0,
            crate::pages::forms::widgets::company_completion_modes(app_state, path),
        );
    }
    if matches!(router.current, crate::navigation::Page::Keybindings(_))
        && !focus.is_some_and(FocusTarget::is_overlay)
    {
        modes.insert(0, ModeId::borrowed("keybindings"));
    }
    if crate::pages::forms::search::active(app_state) {
        modes.insert(0, ModeId::borrowed("form_search"));
    }
    modes
}

pub(crate) fn accepts_text_input(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> bool {
    if matches!(
        focus,
        Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))
    ) && app_state
        .carry_picker
        .as_ref()
        .is_some_and(|carry| !carry.accepts_query())
    {
        return false;
    }
    match focus {
        Some(FocusTarget::Overlay(crate::focus_manager::Control::CommandBar))
        | Some(FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette))
        | Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker))
        | Some(FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette)) => true,
        Some(FocusTarget::Component(_) | FocusTarget::InternalComponent(_)) => {
            tui_pages::canvas::accepts_text_input(current_editor_mode(focus, router, app_state))
        }
        _ => false,
    }
}
