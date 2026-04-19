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
    NonAdmin,
    AddLogic,
    AddTable,
    AddTable2,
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
            // UI / Global keybind scope
            ResolvedAction::Keybind(kb) => {
                if matches!(
                    kb,
                    KeybindAction::Navigation(
                        crate::action_engine::canvas_action::KeybindDefaults::Select
                    )
                ) {
                    if matches!(focus, FocusTarget::Button(_)) {
                        return ActionResolution::PageLogic {
                            page_id: page_id.clone(),
                            action: ResolvedAction::Keybind(kb.clone()),
                        };
                    }

                    if matches!(focus, FocusTarget::DialogButton(_)) {
                        return ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone()));
                    }

                    // CanvasField: route to PageLogic so page can handle (e.g., apply suggestion)
                    if matches!(focus, FocusTarget::CanvasField(_)) {
                        return ActionResolution::PageLogic {
                            page_id: page_id.clone(),
                            action: ResolvedAction::Keybind(kb.clone()),
                        };
                    }
                }

                // Existing match block for other global/page actions
                match kb {
                    KeybindAction::ToggleSidebar
                    | KeybindAction::ToggleBufferList
                    | KeybindAction::OpenSearch
                    | KeybindAction::ForceQuit => {
                        ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone()))
                    }

                    KeybindAction::Save | KeybindAction::SaveAndQuit | KeybindAction::Revert => {
                        ActionResolution::PageLogic {
                            page_id: page_id.clone(),
                            action: ResolvedAction::Keybind(kb.clone()),
                        }
                    }
                    _ => ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone())),
                }
            }

            // Canvas / editor actions
            ResolvedAction::Canvas(ca) => {
                // Route suggestion navigation to PageLogic so page can handle via handle_key_event
                if matches!(
                    ca,
                    CanvasAction::SuggestionDown | CanvasAction::SuggestionUp
                ) {
                    if matches!(focus, FocusTarget::CanvasField(_)) {
                        return ActionResolution::PageLogic {
                            page_id: page_id.clone(),
                            action: ResolvedAction::Canvas(ca.clone()),
                        };
                    }
                }
                match focus {
                    FocusTarget::CanvasField(_) => ActionResolution::CanvasLogic {
                        action: ResolvedAction::Canvas(ca.clone()),
                    },
                    _ => ActionResolution::GlobalLogic(ResolvedAction::Canvas(ca.clone())),
                }
            }
        }
    }
}
