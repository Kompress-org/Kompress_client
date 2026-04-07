// src/action_engine/action_decider/handler.rs
use crate::action_engine::canvas_action::{KeybindAction, ResolvedAction};
use crate::focus_manager::FocusTarget;
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::response::InputHint;
use canvas::CanvasAction;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageIdentifier {
    Intro,
    Login,
    Register,
    Admin,
    AddLogic,
    AddTable,
    Form(String),
}

#[derive(Debug, Clone)]
pub enum ActionResolution {
    /// Action delivered to the Page logic (for buttons/UI)
    PageLogic {
        page_id: PageIdentifier,
        action: ResolvedAction,
    },
    /// Action delivered to the FormEditor (for fields/text)
    CanvasLogic { action: ResolvedAction },
    /// Action delivered to the System (Sidebar/Global)
    GlobalLogic(ResolvedAction),
    /// Raw key passthrough
    Type(KeyChord),
    /// Discovery hints (“Which‑Key” style)
    Wait(Vec<InputHint>),
    /// No target found
    Unresolved,
}

pub struct ActionDecider;

impl ActionDecider {
    pub fn resolve(
        action: &ResolvedAction,
        focus: &FocusTarget,
        page_id: &PageIdentifier,
    ) -> ActionResolution {
        match action {
            ResolvedAction::Focus(intent) => {
                // Focus changes are always handled globally by orchestrator
                ActionResolution::GlobalLogic(ResolvedAction::Focus(intent.clone()))
            }
            ResolvedAction::Keybind(kb) if matches!(focus, FocusTarget::DialogButton(_)) => {
                ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone()))
            }
            // UI / Global keybind scope
            ResolvedAction::Keybind(kb) => match kb {
                KeybindAction::ToggleSidebar
                | KeybindAction::ToggleBufferList
                | KeybindAction::OpenSearch
                | KeybindAction::ForceQuit => {
                    // These are global UI actions
                    ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone()))
                }

                KeybindAction::Save | KeybindAction::SaveAndQuit | KeybindAction::Revert => {
                    // These usually affect a page (form save/revert)
                    ActionResolution::PageLogic {
                        page_id: page_id.clone(),
                        action: ResolvedAction::Keybind(kb.clone()),
                    }
                }
                _ => ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone())),
            },

            // Canvas / editor actions
            ResolvedAction::Canvas(ca) => match focus {
                FocusTarget::CanvasField(_) => ActionResolution::CanvasLogic {
                    // direct editor‑level operation
                    action: ResolvedAction::Canvas(ca.clone()),
                },
                // Usually other focus targets (sidebar, dialog) still treat them as global
                _ => ActionResolution::GlobalLogic(ResolvedAction::Canvas(ca.clone())),
            },
        }
    }
}
