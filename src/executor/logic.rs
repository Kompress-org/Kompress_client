// src/executor/logic.rs
use crate::action_engine::action_decider::handler::{ActionResolution, PageIdentifier};
use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::action_engine::canvas_action::{ResolvedAction, KeybindAction};
use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler;
use crate::pages::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::tui::terminal::core::TerminalCore;
use crate::buffer::BufferState;
use canvas::CanvasAction;
use crossterm::event::{KeyEvent, KeyEventKind, KeyEventState, KeyCode, KeyModifiers};
use crate::input_pipeline::key_chord::KeyChord;
use crate::action_engine::action_decider::handler::ActionDecider;
use crate::action_engine::canvas_action::KeybindActionCommand;
use crate::focus_manager::FocusIntent;
use crate::focus_manager::FocusTarget;
use tracing::debug;

pub struct ActionExecutor;

impl ActionExecutor {
    pub fn execute(
        resolution: ActionResolution,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        grpc: &mut GrpcClient,
        router: &mut Router,
        buffer: &mut BufferState,
        terminal: &mut TerminalCore,
    ) {
        let mut intents = Vec::new();

        match resolution {
            // === Zone 2: Deliver High-Level Intent to Canvas or App ===
            ActionResolution::CanvasLogic { action } => match action {
                ResolvedAction::Canvas(canvas_act) => {
                    if let Page::Form(path) = &mut router.current {
                        if let Some(editor) = state.editor_for_path(path) {
                            editor.execute(canvas_act);
                        }
                    }
                }
                ResolvedAction::Keybind(kb_act) => match kb_act {
                    KeybindAction::ToggleSidebar => {
                        state.ui.show_sidebar = !state.ui.show_sidebar;
                    }
                    KeybindAction::ForceQuit => {
                        let _ = terminal.cleanup();
                        state.interaction.should_exit = true;
                    }
                    KeybindAction::Save
                    | KeybindAction::SaveAndQuit
                    | KeybindAction::Revert => {
                        if let Page::Form(path) = &mut router.current {
                            intents.push(AppAction::FormSave {
                                path: path.clone(),
                            });
                        }
                    }
                    _ => debug!("Unhandled KeybindAction in executor: {:?}", kb_act),
                }
                ResolvedAction::Focus(_) => {
                    // Focus intents shouldn't be in CanvasLogic, but handle gracefully
                    debug!("Focus intent in CanvasLogic - ignoring");
                },
            },

            // === Zone 1 & 2: Deliver Page-Level Intent (UI / Forms) ===
            ActionResolution::PageLogic { action, .. } => {
                let res = match &mut router.current {
                    Page::Login(page) => page.handle_action(&action),
                    Page::Form(path) => {
                        if let Some(state_ref) = state.form_state_for_path(path) {
                            Ok(crate::pages::forms::logic::handle_form_action(
                                &action,
                                state_ref,
                                path,
                            ))
                        } else {
                            Ok(vec![])
                        }
                    }
                    _ => Ok(vec![]),
                };

                match res {
                    Ok(p_intents) if !p_intents.is_empty() => intents = p_intents,
                    _ => Self::apply_universal_navigation(&action, orchestrator),
                }
            }

            // === Zone 3: Raw Keystrokes passthrough ===
            ActionResolution::Type(chord) => {
                debug!("Type received: {:?}, Focus: {:?}", chord.code, orchestrator.focus().current());
                if matches!(orchestrator.focus().current(), Some(FocusTarget::CommandBar)) {
                    if let KeyCode::Char(c) = chord.code {
                        debug!("Pushing char '{}' to command_input", c);
                        state.interaction.command_input.push(c);
                    }
                } else {
                    let ev = KeyEvent {
                        code: chord.code,
                        modifiers: chord.modifiers,
                        kind: KeyEventKind::Press,
                        state: KeyEventState::empty(),
                    };
                    match &mut router.current {
                        Page::Login(s) => { s.editor.handle_key_event(ev); }
                        Page::Register(s) => { s.editor.handle_key_event(ev); }
                        Page::AddTable(s) => { s.editor.handle_key_event(ev); }
                        Page::AddLogic(s) => { s.editor.handle_key_event(ev); }
                        Page::Form(path) => {
                            if let Some(editor) = state.editor_for_path(path) {
                                let _ = editor.handle_key_event(ev);
                            }
                        }
                        _ => {}
                    }
                }
            }

            // === Zone 0: Global, non-editor actions ===
            ActionResolution::GlobalLogic(action) => match action {
                ResolvedAction::Keybind(kb) => match kb {
                    KeybindAction::ToggleSidebar => {
                        state.ui.show_sidebar = !state.ui.show_sidebar;
                    }
                    KeybindAction::ForceQuit => {
                        let _ = terminal.cleanup();
                        state.interaction.should_exit = true;
                    }
                    KeybindAction::CommandLine(KeybindActionCommand::EnterCommandMode) => {
                        orchestrator.apply_focus_intent(FocusIntent::OpenCommandBar);
                        state.interaction.command_input.clear();
                    }
                    KeybindAction::CommandLine(KeybindActionCommand::ExitCommandMode) => {
                        orchestrator.apply_focus_intent(FocusIntent::CloseCommandBar);
                        state.interaction.command_input.clear();
                        state.interaction.command_message.clear();
                    }
                    KeybindAction::CommandLine(KeybindActionCommand::CommandBackspace) => {
                        state.interaction.command_input.pop();
                    }
                    KeybindAction::CommandLine(KeybindActionCommand::CommandExecute) => {
                        let cmd = state.interaction.command_input.trim().to_string();
                        // TODO check if this is correct, it was a problem to implement cos I am
                        // stoopid
                    }
                    _ => {}
                }
                ResolvedAction::Focus(intent) => {
                    orchestrator.apply_focus_intent(intent);
                },
                _ => {}
            },

            // Anything else → ignore
            _ => {}
        }

        // === Handle side effects after intent resolution ===
        for intent in intents {
            match intent {
                AppAction::TriggerLogin { username, password } => {
                    crate::pages::login::logic::handle_login_side_effect(
                        username,
                        password,
                        state,
                        grpc,
                    );
                }
                AppAction::ShowDialog {
                    title,
                    message,
                    buttons,
                    purpose,
                } => {
                    state.ui.dialog.show(&title, &message, buttons, purpose);
                }
                AppAction::HideDialog => state.ui.dialog.hide(),
                intent
                    @ (AppAction::FormSave { .. }
                    | AppAction::FormRevert { .. }
                    | AppAction::FormChangePosition { .. }
                    | AppAction::FormFetchData { .. }) =>
                {
                    crate::pages::forms::logic::handle_side_effect(state, grpc, intent);
                }
                _ => {}
            }
        }
    }

    /// Generic navigation fallback for Up/Down etc. between fields or widgets.
    fn apply_universal_navigation(action: &ResolvedAction, orchestrator: &mut InputOrchestrator) {
        if let ResolvedAction::Canvas(ca) = action {
            match ca {
                CanvasAction::MoveDown
                | CanvasAction::NextField
                | CanvasAction::MoveRight => orchestrator.apply_focus_intent(FocusIntent::Next),
                CanvasAction::MoveUp
                | CanvasAction::PrevField
                | CanvasAction::MoveLeft => orchestrator.apply_focus_intent(FocusIntent::Prev),
                _ => {}
            }
        }
    }
}
