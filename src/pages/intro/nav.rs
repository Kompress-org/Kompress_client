use crate::pages::intro::logic::{handle_intro_selection, IntroOutcome};
use crate::state::app::state::AppState;
use crate::buffer::state::{AppView, BufferState};

/// Public entrypoint used by dispatcher (event.rs).
/// It resolves any runtime context needed by Intro logic.
pub fn resolve_intro_action(
    index: usize,
    app_state: &AppState,
    buffer_state: &BufferState,
) -> IntroOutcome {
    // Compute fallback path (previous form or current table)
    let fallback_path = buffer_state
        .history
        .iter()
        .rev()
        .find_map(|v| match v {
            AppView::Form(p) => Some(p.clone()),
            _ => None,
        })
        .or_else(|| {
            if let (Some(p), Some(t)) = (
                app_state.current_view_profile_name.clone(),
                app_state.current_view_table_name.clone(),
            ) {
                Some(format!("{}/{}", p, t))
            } else {
                None
            }
        });

    // Use existing pure logic
    handle_intro_selection(fallback_path, index)
}
