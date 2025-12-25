// src/action_decider/handler.rs
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::response::InputHint;
use crate::input_pipeline::catalog::NAVIGATION_ACTIONS;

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
    /// Pointer to a specific implementation within a Page (Mode-aware)
    PageLogic {
        page_id: PageIdentifier,
        mode: String,
        action: String,
    },
    /// Pointer to a global system-level action (Mode-agnostic)
    GlobalLogic(String),
    /// Literal character transport
    Type(KeyChord),
    /// Sequence hints for UI discovery
    Wait(Vec<InputHint>),
    /// No implementation found
    Unresolved,
}

pub struct ActionDecider;

impl ActionDecider {
    pub fn resolve(
        action_id: &str,
        mode_stack: &[String],
        focus: &PageIdentifier,
    ) -> ActionResolution {
        // Hierarchical Search through the Mode Stack
        for mode in mode_stack {
            if self::check_capability(focus, mode, action_id) {
                return ActionResolution::PageLogic {
                    page_id: focus.clone(),
                    mode: mode.clone(),
                    action: action_id.to_string(),
                };
            }
        }

        // Fallback to Global System logic
        if self::is_global_logic(action_id) {
            return ActionResolution::GlobalLogic(action_id.to_string());
        }

        ActionResolution::Unresolved
    }
}

fn check_capability(page: &PageIdentifier, mode: &str, action: &str) -> bool {
    if NAVIGATION_ACTIONS.contains(&action) {
        return true;
    }
    match (page, mode, action) {
        // --- FORM PAGE CAPABILITIES ---
        // We don't care about the 'mode' here. If the Form is focused, 
        // it understands these verbs. The user's config.toml decides 
        // which 'mode' actually triggers them.
        (PageIdentifier::Form(_), _, "save") => true,
        (PageIdentifier::Form(_), _, "revert") => true,
        (PageIdentifier::Form(_), _, "next_entry") => true,
        (PageIdentifier::Form(_), _, "previous_entry") => true,

        (PageIdentifier::Login, "common", "save") => true,
        (PageIdentifier::Login, "common", "revert") => true,
        (PageIdentifier::Intro, "common", "next") => true,
        _ => false,
    }
}

fn is_global_logic(action: &str) -> bool {
    matches!(
        action,
        "toggle_sidebar"
            | "toggle_buffer_list"
            | "open_search"
            | "force_quit"
            | "save_and_quit"
            | "next_buffer"
            | "previous_buffer"
            | "close_buffer"
    )
}
