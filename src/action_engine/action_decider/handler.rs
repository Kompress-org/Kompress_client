// src/action_engine/action_decider/handler.rs
use crate::action_engine::canvas_action::{KeybindAction, KeybindActionCommand, ResolvedAction};
use crate::focus_manager::FocusTarget;
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::response::InputHint;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageIdentifier {
    Intro,
    Login,
    Register,
    Admin,
    NonAdmin,
    AddValidation,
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
            // UI / Global keybind scope
            ResolvedAction::Keybind(kb) => {
                if matches!(
                    kb,
                    KeybindAction::CommandLine(KeybindActionCommand::PickerToggle)
                        | KeybindAction::CommandLine(KeybindActionCommand::PickerToggleCurrent)
                ) {
                    return ActionResolution::PageLogic {
                        page_id: page_id.clone(),
                        action: ResolvedAction::Keybind(kb.clone()),
                    };
                }

                if matches!(
                    kb,
                    KeybindAction::Navigation(
                        crate::action_engine::canvas_action::KeybindDefaults::Select
                    )
                ) {
                    if matches!(
                        focus,
                        FocusTarget::Button(_)
                            | FocusTarget::CanvasField(_)
                            | FocusTarget::InternalCanvasField(_)
                            | FocusTarget::Section(_)
                            | FocusTarget::SectionItem { .. }
                    ) {
                        return ActionResolution::PageLogic {
                            page_id: page_id.clone(),
                            action: ResolvedAction::Keybind(kb.clone()),
                        };
                    }

                    if matches!(focus, FocusTarget::DialogButton(_)) {
                        return ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone()));
                    }
                }

                // Existing match block for other global/page actions
                match kb {
                    KeybindAction::ToggleSidebar
                    | KeybindAction::ToggleBufferList
                    | KeybindAction::ForceQuit => {
                        ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone()))
                    }

                    KeybindAction::Save | KeybindAction::SaveAndQuit | KeybindAction::Revert => {
                        ActionResolution::PageLogic {
                            page_id: page_id.clone(),
                            action: ResolvedAction::Keybind(kb.clone()),
                        }
                    }
                    KeybindAction::PreviousEntry | KeybindAction::NextEntry
                        if matches!(page_id, PageIdentifier::Form(_)) =>
                    {
                        ActionResolution::PageLogic {
                            page_id: page_id.clone(),
                            action: ResolvedAction::Keybind(kb.clone()),
                        }
                    }
                    _ => ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone())),
                }
            }

            // Canvas / editor actions
            ResolvedAction::Canvas(ca) => match focus {
                FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_) => {
                    ActionResolution::CanvasLogic {
                        action: ResolvedAction::Canvas(ca.clone()),
                    }
                }
                _ => ActionResolution::GlobalLogic(ResolvedAction::Canvas(ca.clone())),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ActionDecider, ActionResolution, PageIdentifier};
    use crate::action_engine::canvas_action::{KeybindAction, ResolvedAction};
    use crate::focus_manager::FocusTarget;

    #[test]
    fn previous_entry_routes_to_form_page_logic() {
        let resolution = ActionDecider::resolve(
            &ResolvedAction::Keybind(KeybindAction::PreviousEntry),
            &FocusTarget::CanvasField(0),
            &PageIdentifier::Form("profile/table".to_string()),
        );

        assert!(matches!(
            resolution,
            ActionResolution::PageLogic {
                action: ResolvedAction::Keybind(KeybindAction::PreviousEntry),
                ..
            }
        ));
    }

    #[test]
    fn previous_entry_stays_global_outside_forms() {
        let resolution = ActionDecider::resolve(
            &ResolvedAction::Keybind(KeybindAction::PreviousEntry),
            &FocusTarget::Sidebar,
            &PageIdentifier::Admin,
        );

        assert!(matches!(
            resolution,
            ActionResolution::GlobalLogic(ResolvedAction::Keybind(
                KeybindAction::PreviousEntry
            ))
        ));
    }
}
