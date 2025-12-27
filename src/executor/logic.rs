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
use tracing::debug;

pub struct ActionExecutor;

impl ActionExecutor {
    pub fn execute(
        resolution: ActionResolution,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        grpc: &mut GrpcClient,
        router: &mut Router,
        _buffer: &mut BufferState,
        terminal: &mut TerminalCore,
    ) {
        let mut intents = Vec::new();

        match resolution {
            // === Zone 2: Deliver High-Level Intent to Canvas or App ===
            ActionResolution::CanvasLogic { action } => {
                match action {
                    // --- Canvas actions go directly to the editor ---
                    ResolvedAction::Canvas(canvas_act) => {
                        // Find whichever editor corresponds to the focused form
                        if let Page::Form(path) = &mut router.current {
                            if let Some(editor) = state.editor_for_path(path) {
                                editor.execute(canvas_act);
                            }
                        }
                    }

                    // --- Global keybind actions handled at the app-layer ---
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
                            // Convert into form save/revert intents for the current form
                            if let Page::Form(path) = &mut router.current {
                                intents.push(AppAction::FormSave {
                                    path: path.clone(),
                                });
                            }
                        }
                        _ => {
                            // For example: unhandled variants like ToggleBufferList or OpenSearch
                            // Just ignore or log them for now
                            tracing::debug!("KeybindAction {:?} not handled by executor", kb_act);
                        }
                    },
                }
            }

            // === Zone 1 & 2: Deliver Page-Level Intent (UI / Forms) ===
            ActionResolution::PageLogic { action, .. } => {
                let res = match &mut router.current {
                    Page::Login(s) => s.handle_action(&action.to_string()),
                    Page::Form(path) => {
                        if let Some(fs) = state.form_state_for_path(path) {
                            Ok(crate::pages::forms::logic::handle_form_action(
                                &action.to_string(),
                                fs,
                                path,
                            ))
                        } else {
                            Ok(vec![])
                        }
                    }
                    // Optional: add other pages later
                    _ => Ok(vec![]),
                };

                match res {
                    Ok(p_intents) if !p_intents.is_empty() => intents = p_intents,
                    // UNIVERSAL NAVIGATION FALLBACK (typed)
                    _ => Self::apply_universal_navigation(&action, orchestrator),
                }
            }

            // === Zone 3: Deliver Raw Keystrokes ===
            ActionResolution::Type(chord) => {
                let ev = KeyEvent {
                    code: chord.code,
                    modifiers: chord.modifiers,
                    kind: KeyEventKind::Press,
                    state: KeyEventState::empty(),
                };
                match &mut router.current {
                    Page::Login(s) => { let _ = s.editor.handle_key_event(ev); }
                    Page::Register(s) => { let _ = s.editor.handle_key_event(ev); }
                    Page::AddTable(s) => { let _ = s.editor.handle_key_event(ev); }
                    Page::AddLogic(s) => { let _ = s.editor.handle_key_event(ev); }
                    Page::Form(path) => {
                        if let Some(editor) = state.editor_for_path(path) {
                            let _ = editor.handle_key_event(ev);
                        }
                    }
                    _ => {}
                }
            }

            // === Zone 0: Global (non-editor) actions ===
            ActionResolution::GlobalLogic(action) => match action {
                ResolvedAction::Keybind(kb) => match kb {
                    KeybindAction::ToggleSidebar => {
                        state.ui.show_sidebar = !state.ui.show_sidebar;
                    }
                    KeybindAction::ForceQuit => {
                        let _ = terminal.cleanup();
                        state.interaction.should_exit = true;
                    }
                    _ => {}
                },
                _ => {}
            },

            _ => {}
        }

        // --- Handle Side Effects after intent resolution ---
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
                | CanvasAction::MoveRight => orchestrator.focus_manager.next(),
                CanvasAction::MoveUp
                | CanvasAction::PrevField
                | CanvasAction::MoveLeft => orchestrator.focus_manager.prev(),
                _ => {}
            }
        }
    }

    /// (Legacy) Converts symbolic nav actions into a simulated event for the TUI editor.
    /// Still useful when raw typing is required.
    fn action_to_event(action: &str) -> KeyEvent {
        let code = match action {
            "nav_up" => KeyCode::Up,
            "nav_down" => KeyCode::Down,
            "nav_left" => KeyCode::Left,
            "nav_right" => KeyCode::Right,
            "nav_next" => KeyCode::Tab,
            "nav_prev" => KeyCode::BackTab,
            "nav_select" => KeyCode::Enter,
            "nav_esc" => KeyCode::Esc,
            _ => KeyCode::Null,
        };
        KeyEvent {
            code,
            modifiers: KeyModifiers::empty(),
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        }
    }
}
