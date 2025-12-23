// src/action_decider/executor.rs
use crate::action_engine::action_decider::handler::{ActionResolution, PageIdentifier};
use crate::state::app::state::AppState;

pub struct ActionExecutor;

impl ActionExecutor {
    pub fn execute(resolution: ActionResolution, state: &mut AppState) {
        match resolution {
            ActionResolution::PageLogic {
                page_id,
                mode,
                action,
            } => match page_id {
                PageIdentifier::Login => {
                    crate::pages::login::logic::handle_action2(state, &mode, &action);
                }
                PageIdentifier::Intro => {
                }
                PageIdentifier::Form(path) => {
                }
                _ => tracing::warn!("Logic for {:?} not implemented", page_id),
            },
            ActionResolution::GlobalLogic(action) => {
                Self::execute_global(state, &action);
            }
            ActionResolution::Type(chord) => {
                // If focus is a form, send key to editor
                if let (Some(p), Some(t)) = (
                    &state.current_view_profile_name,
                    &state.current_view_table_name,
                ) {
                    let path = format!("{}/{}", p, t);
                    if let Some(editor) = state.editor_for_path(&path) {
                        // editor.handle_key(chord);
                    }
                }
            }
            ActionResolution::Wait(hints) => {
                // state.ui.dialog.set_hints(hints);
            }
            ActionResolution::Unresolved => {
                // state.ui.dialog.clear_hints();
            }
        }
    }

    fn execute_global(state: &mut AppState, action: &str) {
        match action {
            "toggle_sidebar" => state.ui.show_sidebar = !state.ui.show_sidebar,
            "force_quit" => { /* process exit */ }
            _ => {}
        }
    }
}
