// src/action_engine/canvas_action.rs

use crate::focus_manager::FocusIntent;
use canvas::CanvasAction;
use strum_macros::Display;

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum KeybindAction {
    #[strum(serialize = "toggle_sidebar")]
    ToggleSidebar,
    #[strum(serialize = "toggle_buffer_list")]
    ToggleBufferList,
    #[strum(serialize = "open_search")]
    OpenSearch,
    #[strum(serialize = "force_quit")]
    ForceQuit,
    #[strum(serialize = "save")]
    Save,
    #[strum(serialize = "save_and_quit")]
    SaveAndQuit,
    #[strum(serialize = "revert")]
    Revert,

    // Command mode
    EnterCommandMode,
    ExitCommandMode,
    CommandExecute,
    CommandBackspace,

    // Buffer
    NextBuffer,
    PreviousBuffer,
    CloseBuffer,
}

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum ResolvedAction {
    #[strum(serialize = "keybind_{0}")]
    Keybind(KeybindAction),
    #[strum(serialize = "canvas_{0:?}")]
    Canvas(CanvasAction),
    Focus(FocusIntent),
}
