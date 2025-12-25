// src/executor/logic.rs
use crate::action_engine::action_decider::handler::{ActionResolution, PageIdentifier};
use crate::action_engine::orchestrator::logic::InputOrchestrator; // ADDED
use crate::action_engine::orchestrator::focus::FocusIdentity; // ADDED
use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler; 
use crate::pages::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::tui::terminal::core::TerminalCore;
use crate::buffer::BufferState;
use crate::input_pipeline::catalog::NAVIGATION_ACTIONS; // ADDED
use crossterm::event::{KeyEvent, KeyEventKind, KeyEventState, KeyCode, KeyModifiers};

pub struct ActionExecutor;

impl ActionExecutor {
    pub fn execute(
        resolution: ActionResolution,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator, // ADDED: Pass the authority
        grpc: &mut GrpcClient,
        router: &mut Router,
        _buffer: &mut BufferState,
        terminal: &mut TerminalCore,
    ) {
        let mut intents = Vec::new();

        match resolution {
            // Zone 2: Deliver High-Level Intent to Canvas
            ActionResolution::CanvasLogic { action } => {
                let ev = Self::action_to_event(&action);
                // TODO: [BRIDGE] Update canvas crate to handle actions as strings
                match &mut router.current {
                    Page::Login(s) => { s.editor.handle_key_event(ev); }
                    Page::Register(s) => { s.editor.handle_key_event(ev); }
                    Page::AddTable(s) => { s.editor.handle_key_event(ev); }
                    Page::AddLogic(s) => { s.editor.handle_key_event(ev); }
                    Page::Form(path) => {
                        if let Some(editor) = state.editor_for_path(path) {
                            editor.handle_key_event(ev);
                        }
                    }
                    _ => {}
                }
            }

            // Zone 1 & 2: Deliver intent to Page Logic
            ActionResolution::PageLogic { action, .. } => {
                let res = match &mut router.current {
                    Page::Login(s) => s.handle_action(&action),
                    Page::Form(path) => {
                        if let Some(fs) = state.form_state_for_path(path) {
                            Ok(crate::pages::forms::logic::handle_form_action(&action, fs, path))
                        } else {
                            Ok(vec![])
                        }
                    }
                    // Page::Register(s) => s.handle_action(&action),
                    // Page::AddTable(s) => s.handle_action(&action),
                    // Page::AddLogic(s) => s.handle_action(&action),
                    _ => Ok(vec![]),
                };

                match res {
                    Ok(p_intents) if !p_intents.is_empty() => {
                        intents = p_intents;
                    }
                    // UNIVERSAL NAVIGATION FALLBACK: 
                    // If page returned nothing and it's a nav action, use FocusManager
                    _ if NAVIGATION_ACTIONS.contains(&action.as_str()) => {
                        Self::apply_universal_navigation(&action, orchestrator);
                    }
                    _ => {}
                }
            }

            // Zone 3: Deliver Raw Keystrokes
            ActionResolution::Type(chord) => {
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
                    Page::Form(path) => { if let Some(editor) = state.editor_for_path(path) { editor.handle_key_event(ev); } }
                    _ => {}
                }
            }

            ActionResolution::GlobalLogic(action) => {
                match action.as_str() {
                    "toggle_sidebar" => state.ui.show_sidebar = !state.ui.show_sidebar,
                    "force_quit" => {
                        let _ = terminal.cleanup();
                        std::process::exit(0);
                    }
                    _ => {}
                }
            }
            _ => {}
        }

        // --- Side Effect Logic ---
        for intent in intents {
            match intent {
                AppAction::TriggerLogin { username, password } => {
                    crate::pages::login::logic::handle_login_side_effect(username, password, state, grpc);
                }
                AppAction::ShowDialog { title, message, buttons, purpose } => {
                    state.ui.dialog.show(&title, &message, buttons, purpose);
                }
                AppAction::HideDialog => state.ui.dialog.hide(),
                intent @ (AppAction::FormSave { .. } | AppAction::FormRevert { .. } | AppAction::FormChangePosition { .. } | AppAction::FormFetchData { .. }) => {
                    crate::pages::forms::logic::handle_side_effect(state, grpc, intent);
                }
                _ => {}
            }
        }
    }

    /// The generic logic to move between targets in FocusManager
    fn apply_universal_navigation(action: &str, orchestrator: &mut InputOrchestrator) {
        match action {
            "nav_down" | "nav_next" | "nav_right" => orchestrator.focus_manager.next(),
            "nav_up" | "nav_prev" | "nav_left" => orchestrator.focus_manager.prev(),
            _ => {}
        }
    }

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
        KeyEvent { code, modifiers: KeyModifiers::empty(), kind: KeyEventKind::Press, state: KeyEventState::empty() }
    }
}
