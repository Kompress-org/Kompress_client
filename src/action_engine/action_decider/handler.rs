// src/action_engine/action_decider/handler.rs
use crate::focus_manager::FocusTarget;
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
    /// Action delivered to the Page logic (for buttons/UI)
    PageLogic {
        page_id: PageIdentifier,
        action: String,
    },
    /// Action delivered to the FormEditor (for fields/text)
    CanvasLogic {
        action: String,
    },
    /// Action delivered to the System (Sidebar/Global)
    GlobalLogic(String),
    /// Raw key passthrough
    Type(KeyChord),
    /// Discovery hints
    Wait(Vec<InputHint>),
    /// No target found
    Unresolved,
}

pub struct ActionDecider;

impl ActionDecider {
    pub fn resolve(
        action_id: &str,
        focus: &FocusTarget,
        page_id: &PageIdentifier,
    ) -> ActionResolution {
        // 1. Global System actions always take priority
        if is_global_logic(action_id) {
            return ActionResolution::GlobalLogic(action_id.to_string());
        }

        // 2. Page Capability check (Priority over Canvas)
        // This ensures 'save' goes to the Page even if focus is in a text field
        if self::check_capability(page_id, action_id) {
            return ActionResolution::PageLogic {
                page_id: page_id.clone(),
                action: action_id.to_string(),
            };
        }

        // 3. Delegate to Focus "Address"
        match focus {
            FocusTarget::CanvasField(_) => ActionResolution::CanvasLogic {
                action: action_id.to_string(),
            },
            FocusTarget::Button(_) => ActionResolution::PageLogic {
                page_id: page_id.clone(),
                action: action_id.to_string(),
            },
            FocusTarget::Sidebar | FocusTarget::CommandBar => {
                ActionResolution::GlobalLogic(action_id.to_string())
            }
            FocusTarget::DialogButton(_) | FocusTarget::SearchPalette => {
                ActionResolution::GlobalLogic(action_id.to_string())
            }
        }
    }
}

/// Verify if the Page or Context is capable of performing the requested action string.
fn check_capability(page: &PageIdentifier, action: &str) -> bool {
    // Standard navigation is universally supported by Pages
    if NAVIGATION_ACTIONS.contains(&action) {
        return true;
    }

    match (page, action) {
        // Custom Page-specific Capabilities
        (PageIdentifier::Form(_), "save") => true,
        (PageIdentifier::Form(_), "revert") => true,
        (PageIdentifier::Form(_), "next_entry") => true,
        (PageIdentifier::Form(_), "previous_entry") => true,
        (PageIdentifier::Login, "save") | (PageIdentifier::Login, "revert") => true,
        (PageIdentifier::Intro, "next") => true,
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
