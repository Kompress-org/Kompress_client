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
        (PageIdentifier::Form(_), "edit", "save") => true,
        (PageIdentifier::Form(_), "read_only", "save") => true,
        (PageIdentifier::Form(_), "common", "revert") => true,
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
