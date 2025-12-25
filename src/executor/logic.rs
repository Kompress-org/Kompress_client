// src/executor/logic.rs
use crate::action_engine::action_decider::handler::{ActionResolution, PageIdentifier};
use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler; // IMPORTANT
use crate::pages::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::tui::terminal::core::TerminalCore;
use crate::buffer::BufferState;
use crossterm::event::{KeyEvent, KeyEventKind, KeyEventState, KeyCode, KeyModifiers};

pub struct ActionExecutor;

impl ActionExecutor {
    pub fn execute(
        resolution: ActionResolution,
        state: &mut AppState,
        grpc: &mut GrpcClient,
        router: &mut Router,
        _buffer: &mut BufferState,
        terminal: &mut TerminalCore,
    ) {
        let mut intents = Vec::new();

        match resolution {
            ActionResolution::CanvasLogic { action } => {
                // TODO: [REFACTOR] Replace this manual match with a Trait (e.g., HasEditor) 
                // implemented by the Page Enum to avoid matching on every new page.
                let ev = Self::action_to_event(&action);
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
                    Page::Form(path) => {
                        if let Some(editor) = state.editor_for_path(path) {
                            editor.handle_key_event(ev);
                        }
                    }
                    _ => {}
                }
            }

            ActionResolution::PageLogic { action, .. } => {
                let res = match &mut router.current {
                    Page::Login(s) => s.handle_action(&action),
                    // Page::Register(s) => s.handle_action(&action),
                    // Page::AddTable(s) => s.handle_action(&action),
                    // Page::AddLogic(s) => s.handle_action(&action),
                    _ => Ok(vec![]),
                };
                if let Ok(p_intents) = res { intents = p_intents; }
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

        // --- Side Effects ---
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

    // TODO: [REPLACEMENT] Remove this helper once the 'canvas' crate 
    // is updated to accept String Action IDs directly in a new handle_action() method.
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
