// src/interaction/routing/handler.rs
use crate::focus_manager::FocusTarget;
use crate::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, ResolvedAction,
};
use tui_pages::canvas::CanvasAction;
use tui_pages::{InputHint, KeyChord};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageIdentifier {
    Welcome,
    Connections,
    Intro,
    Auth,
    Login,
    Register,
    ChangePassword,
    SshAuth,
    Security,
    ResetPassword,
    Admin,
    NonAdmin,
    AddValidation,
    AddValidationSet,
    AddValidationRule,
    AddValidationRulePicker,
    AddLogic,
    AddTable,
    Form(String),
    Preview,
    Accounting,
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
    fn page_owns_select(focus: &FocusTarget) -> bool {
        matches!(
            focus,
            FocusTarget::Button(crate::focus_manager::Control::Button(_))
                | FocusTarget::CanvasField(_)
                | FocusTarget::InternalCanvasField(_)
                | FocusTarget::Section(_)
                | FocusTarget::SectionItem { .. }
        )
    }

    fn page_owns_exit(focus: &FocusTarget) -> bool {
        matches!(
            focus,
            FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_)
        )
    }

    pub fn resolve(
        action: &ResolvedAction,
        focus: &FocusTarget,
        page_id: &PageIdentifier,
    ) -> ActionResolution {
        if matches!(page_id, PageIdentifier::Connections) && !focus.is_overlay()
            && matches!(action, ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)
                | ResolvedAction::Keybind(KeybindAction::Navigation(crate::interaction::action::KeybindDefaults::Escape)))
        {
            return ActionResolution::PageLogic { page_id: page_id.clone(), action: action.clone() };
        }
        if !matches!(focus, FocusTarget::Overlay(crate::focus_manager::Control::CommandBar) | FocusTarget::Overlay(crate::focus_manager::Control::Picker) | FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette) | FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette) | FocusTarget::ModalItem(_))
            && ((matches!(page_id, PageIdentifier::Preview) && matches!(focus, FocusTarget::Section(0)) && matches!(action,
                ResolvedAction::Keybind(KeybindAction::GoToDefinition | KeybindAction::Navigation(_))
                | ResolvedAction::Canvas(_) | ResolvedAction::Intent(tui_pages::InteractionIntent::Move(_))))
                || (matches!(page_id, PageIdentifier::Accounting) && matches!(action,
                    ResolvedAction::Keybind(KeybindAction::PreviousEntry | KeybindAction::NextEntry))))
        {
            return ActionResolution::PageLogic { page_id: page_id.clone(), action: action.clone() };
        }
        match action {
            ResolvedAction::Intent(intent) => match intent {
                tui_pages::InteractionIntent::Select
                    if Self::page_owns_select(focus) =>
                {
                    ActionResolution::PageLogic {
                        page_id: page_id.clone(),
                        action: ResolvedAction::Intent(*intent),
                    }
                }
                tui_pages::InteractionIntent::Exit
                    if Self::page_owns_exit(focus) =>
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
                        | KeybindAction::CommandLine(KeybindActionCommand::FormSearch)
                        | KeybindAction::CommandLine(KeybindActionCommand::FormFilter)
                        | KeybindAction::CommandLine(KeybindActionCommand::ToggleGridView)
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
                    FocusTarget::Overlay(crate::focus_manager::Control::Picker) | FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette) | FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette)
                ) {
                    return ActionResolution::Unresolved;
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
                    | KeybindAction::ArchiveEntry
                    | KeybindAction::GoToDefinition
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
    fn connections_owns_exit_without_stealing_dialog_exit() {
        for action in [ResolvedAction::Intent(InteractionIntent::Exit),
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Escape))] {
            for focus in [FocusTarget::SectionItem { section: 0, item: 0 }, FocusTarget::Button(crate::focus_manager::Control::Button(0))] {
                assert!(matches!(ActionDecider::resolve(&action, &focus, &PageIdentifier::Connections),
                    ActionResolution::PageLogic { .. }));
            }
            assert!(!matches!(ActionDecider::resolve(&action, &FocusTarget::ModalItem(0), &PageIdentifier::Connections),
                ActionResolution::PageLogic { .. }));
        }
    }

    #[test]
    fn accounting_navigation_preserves_canvas_and_preview_does_not_steal_sidebar_keys() {
        let down = ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Down));
        assert!(matches!(ActionDecider::resolve(&down, &FocusTarget::CanvasField(0), &PageIdentifier::Accounting), ActionResolution::CanvasLogic { .. }));
        assert!(matches!(ActionDecider::resolve(&down, &FocusTarget::Section(0), &PageIdentifier::Preview), ActionResolution::PageLogic { .. }));
        assert!(matches!(ActionDecider::resolve(&down, &FocusTarget::Overlay(crate::focus_manager::Control::Sidebar), &PageIdentifier::Preview), ActionResolution::GlobalLogic(_)));
        assert!(matches!(ActionDecider::resolve(&down, &FocusTarget::Overlay(crate::focus_manager::Control::Picker), &PageIdentifier::Preview), ActionResolution::GlobalLogic(_)));
        let next = ResolvedAction::Keybind(KeybindAction::NextEntry);
        assert!(matches!(ActionDecider::resolve(&next, &FocusTarget::CanvasField(0), &PageIdentifier::Accounting), ActionResolution::PageLogic { .. }));
    }

    #[test]
    fn select_intent_uses_page_ownership() {
        let action = ResolvedAction::Intent(InteractionIntent::Select);
        for focus in [
            FocusTarget::Button(crate::focus_manager::Control::Button(0)),
            FocusTarget::SectionItem {
                section: 1,
                item: 2,
            },
        ] {
            assert!(matches!(
                ActionDecider::resolve(&action, &focus, &PageIdentifier::AddTable),
                ActionResolution::PageLogic { .. }
            ));
        }

        assert!(matches!(
            ActionDecider::resolve(
                &action,
                &FocusTarget::ModalItem(0),
                &PageIdentifier::AddTable,
            ),
            ActionResolution::GlobalLogic(_)
        ));
    }

    #[test]
    fn exit_intent_uses_page_ownership() {
        let action = ResolvedAction::Intent(InteractionIntent::Exit);
        assert!(matches!(
            ActionDecider::resolve(
                &action,
                &FocusTarget::CanvasField(0),
                &PageIdentifier::AddValidation,
            ),
            ActionResolution::PageLogic { .. }
        ));

        assert!(matches!(
            ActionDecider::resolve(
                &action,
                &FocusTarget::SectionItem {
                    section: 0,
                    item: 0,
                },
                &PageIdentifier::AddValidation,
            ),
            ActionResolution::GlobalLogic(_)
        ));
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
            &FocusTarget::Overlay(crate::focus_manager::Control::Sidebar),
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
            &FocusTarget::Overlay(crate::focus_manager::Control::Picker),
            &PageIdentifier::Admin,
        );

        assert!(matches!(resolution, ActionResolution::Unresolved));
    }

    #[test]
    fn buffer_actions_route_to_global_logic() {
        let resolution = ActionDecider::resolve(
            &ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)),
            &FocusTarget::Button(crate::focus_manager::Control::Button(0)),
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
            &FocusTarget::Button(crate::focus_manager::Control::Button(0)),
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
            &FocusTarget::Button(crate::focus_manager::Control::Button(0)),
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
