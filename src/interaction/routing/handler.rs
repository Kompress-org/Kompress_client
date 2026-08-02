// src/interaction/routing/handler.rs
use crate::focus_manager::FocusTarget;
use crate::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
};
use tui_pages::canvas::CanvasAction;
use tui_pages::{InputHint, KeyChord};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageIdentifier {
    Intro,
    Login,
    Register,
    Admin,
    NonAdmin,
    AddValidation,
    AddValidationSet,
    AddValidationRule,
    AddValidationRulePicker,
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
    Wait(Vec<InputHint<ResolvedAction>>),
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
            ResolvedAction::Intent(intent) => match intent {
                tui_pages::InteractionIntent::Select
                    if matches!(
                        focus,
                        FocusTarget::Button(_)
                            | FocusTarget::CanvasField(_)
                            | FocusTarget::InternalCanvasField(_)
                            | FocusTarget::Section(_)
                            | FocusTarget::SectionItem { .. }
                    ) =>
                {
                    ActionResolution::PageLogic {
                        page_id: page_id.clone(),
                        action: ResolvedAction::Intent(*intent),
                    }
                }
                tui_pages::InteractionIntent::Exit
                    if matches!(
                        focus,
                        FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_)
                    ) =>
                {
                    ActionResolution::PageLogic {
                        page_id: page_id.clone(),
                        action: ResolvedAction::Intent(*intent),
                    }
                }
                _ => ActionResolution::GlobalLogic(ResolvedAction::Intent(*intent)),
            },
            ResolvedAction::Focus(intent) => {
                // Focus changes are always handled globally by orchestrator
                ActionResolution::GlobalLogic(ResolvedAction::Focus(intent.clone()))
            }
            // UI / Global keybind scope
            ResolvedAction::Keybind(kb) => {
                if let KeybindAction::Navigation(nav) = kb {
                    if matches!(
                        focus,
                        FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_)
                    ) {
                        let canvas_action = match nav {
                            crate::interaction::action::KeybindDefaults::Up => {
                                Some(CanvasAction::MoveUp)
                            }
                            crate::interaction::action::KeybindDefaults::Down => {
                                Some(CanvasAction::MoveDown)
                            }
                            crate::interaction::action::KeybindDefaults::Left => {
                                Some(CanvasAction::MoveLeft)
                            }
                            crate::interaction::action::KeybindDefaults::Right => {
                                Some(CanvasAction::MoveRight)
                            }
                            crate::interaction::action::KeybindDefaults::Next => {
                                Some(CanvasAction::NextField)
                            }
                            crate::interaction::action::KeybindDefaults::Prev => {
                                Some(CanvasAction::PrevField)
                            }
                            _ => None,
                        };

                        if let Some(action) = canvas_action {
                            return ActionResolution::CanvasLogic {
                                action: ResolvedAction::Canvas(action),
                            };
                        }
                    }
                }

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
                    KeybindAction::CommandLine(KeybindActionCommand::EnterCommandMode)
                ) && matches!(
                    focus,
                    FocusTarget::Picker | FocusTarget::FindFilePalette | FocusTarget::SearchPalette
                ) {
                    return ActionResolution::Unresolved;
                }

                if matches!(
                    kb,
                    KeybindAction::Navigation(crate::interaction::action::KeybindDefaults::Escape)
                ) && matches!(
                    focus,
                    FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_)
                ) {
                    return ActionResolution::PageLogic {
                        page_id: page_id.clone(),
                        action: ResolvedAction::Keybind(kb.clone()),
                    };
                }

                if matches!(
                    kb,
                    KeybindAction::Navigation(crate::interaction::action::KeybindDefaults::Select)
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
                    KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)
                        if matches!(page_id, PageIdentifier::Form(_)) =>
                    {
                        ActionResolution::PageLogic {
                            page_id: page_id.clone(),
                            action: ResolvedAction::Keybind(kb.clone()),
                        }
                    }
                    KeybindAction::ToggleSidebar
                    | KeybindAction::ToggleBufferList
                    | KeybindAction::Buffer(_)
                    | KeybindAction::Pane(_)
                    | KeybindAction::ForceQuit => {
                        ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb.clone()))
                    }

                    KeybindAction::Save
                    | KeybindAction::SaveAndNextEntry
                    | KeybindAction::SaveAndQuit
                    | KeybindAction::Revert
                    | KeybindAction::RevertAndPreviousEntry => ActionResolution::PageLogic {
                        page_id: page_id.clone(),
                        action: ResolvedAction::Keybind(kb.clone()),
                    },
                    KeybindAction::PreviousEntry
                    | KeybindAction::NextEntry
                    | KeybindAction::DeleteEntry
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
    use crate::focus_manager::FocusTarget;
    use crate::interaction::action::{
        KeybindAction, KeybindActionBuffer, KeybindActionCommand, KeybindDefaults, ResolvedAction,
    };
    use tui_pages::canvas::CanvasAction;
    use tui_pages::InteractionIntent;

    #[test]
    fn select_intent_routes_buttons_and_section_items_to_page_logic() {
        for focus in [
            FocusTarget::Button(0),
            FocusTarget::SectionItem {
                section: 1,
                item: 2,
            },
        ] {
            let resolution = ActionDecider::resolve(
                &ResolvedAction::Intent(InteractionIntent::Select),
                &focus,
                &PageIdentifier::AddTable,
            );

            assert!(matches!(
                resolution,
                ActionResolution::PageLogic {
                    action: ResolvedAction::Intent(InteractionIntent::Select),
                    ..
                }
            ));
        }
    }

    #[test]
    fn exit_intent_routes_canvas_to_page_logic_but_other_focus_globally() {
        let canvas = ActionDecider::resolve(
            &ResolvedAction::Intent(InteractionIntent::Exit),
            &FocusTarget::CanvasField(0),
            &PageIdentifier::AddValidation,
        );
        assert!(matches!(canvas, ActionResolution::PageLogic { .. }));

        let section = ActionDecider::resolve(
            &ResolvedAction::Intent(InteractionIntent::Exit),
            &FocusTarget::SectionItem {
                section: 0,
                item: 0,
            },
            &PageIdentifier::AddValidation,
        );
        assert!(matches!(section, ActionResolution::GlobalLogic(_)));
    }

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
            ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::PreviousEntry))
        ));
    }

    #[test]
    fn navigation_down_on_canvas_routes_to_canvas_movement() {
        let resolution = ActionDecider::resolve(
            &ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Down)),
            &FocusTarget::CanvasField(0),
            &PageIdentifier::AddValidationSet,
        );

        assert!(matches!(
            resolution,
            ActionResolution::CanvasLogic {
                action: ResolvedAction::Canvas(CanvasAction::MoveDown),
            }
        ));
    }

    #[test]
    fn enter_command_mode_on_picker_is_unresolved() {
        let resolution = ActionDecider::resolve(
            &ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::EnterCommandMode,
            )),
            &FocusTarget::Picker,
            &PageIdentifier::Admin,
        );

        assert!(matches!(resolution, ActionResolution::Unresolved));
    }

    #[test]
    fn buffer_actions_route_to_global_logic() {
        let resolution = ActionDecider::resolve(
            &ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)),
            &FocusTarget::Button(0),
            &PageIdentifier::Admin,
        );

        assert!(matches!(
            resolution,
            ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::Buffer(
                KeybindActionBuffer::CloseBuffer
            )))
        ));
    }

    #[test]
    fn close_buffer_routes_to_global_logic_for_print_page_identifier() {
        let resolution = ActionDecider::resolve(
            &ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)),
            &FocusTarget::Button(0),
            &PageIdentifier::NonAdmin,
        );

        assert!(matches!(
            resolution,
            ActionResolution::GlobalLogic(ResolvedAction::Keybind(KeybindAction::Buffer(
                KeybindActionBuffer::CloseBuffer
            )))
        ));
    }

    #[test]
    fn close_buffer_routes_to_page_logic_for_forms() {
        let resolution = ActionDecider::resolve(
            &ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)),
            &FocusTarget::Button(0),
            &PageIdentifier::Form("profile/table".to_string()),
        );

        assert!(matches!(
            resolution,
            ActionResolution::PageLogic {
                page_id: PageIdentifier::Form(path),
                action: ResolvedAction::Keybind(KeybindAction::Buffer(
                    KeybindActionBuffer::CloseBuffer
                )),
            } if path == "profile/table"
        ));
    }
}
