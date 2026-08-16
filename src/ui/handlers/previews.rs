//! Keeping locally built previews in step with the forms they describe.
//!
//! This is the layer that knows about application state. The provider API in
//! [`crate::pages::preview`] answers questions about a single form and nothing
//! else; finding which forms are on screen, looking them up and storing the
//! result is orchestration, and it lives here.

use crate::buffer::state::{AppView, BufferState};
use crate::pages::preview::{LocalPreview, PreviewProvider, PreviewTarget, provider};
use crate::state::app::state::AppState;

/// Rebuild one local preview from its form, if it is missing or out of date.
///
/// Called when the user opens a preview and while it is on screen, which is the
/// whole of its life: nothing keeps a local preview warm in the background.
pub fn refresh_local(state: &mut AppState, local: LocalPreview, target: &PreviewTarget) -> bool {
    let path = local.form_path(target);
    let Some(fingerprint) = state
        .form_state_for_path_ref(&path)
        .map(|form| local.fingerprint(form, &state.carry_preview))
    else {
        return false;
    };
    if !state.preview.needs_local_view(target, fingerprint) {
        return false;
    }
    let Some(document) = state
        .form_state_for_path_ref(&path)
        .map(|form| local.build(form, &state.carry_preview))
    else {
        return false;
    };
    state
        .preview
        .seed_local_view(target.clone(), fingerprint, document);
    true
}

/// Keep every local preview currently on screen in step with its form.
pub fn refresh_visible_local(state: &mut AppState, buffer: &BufferState) -> bool {
    let visible = buffer
        .panes()
        .iter()
        .filter_map(|pane| match &pane.view {
            AppView::Preview { target } => match provider(&target.kind) {
                Some(PreviewProvider::Local(local)) => Some((local, target.clone())),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();

    let mut changed = false;
    for (local, target) in visible {
        changed |= refresh_local(state, local, &target);
    }
    changed
}
