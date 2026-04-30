// src/action_engine/canvas_action.rs

use crate::focus_manager::FocusIntent;
use canvas::CanvasAction;
use strum_macros::Display;

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum KeybindActionCommand {
    EnterCommandMode,
    ExitCommandMode,
    CommandExecute, // "Enter pressed" - gets intercepted by orchestrator
    CommandBackspace,
    CommandAutocomplete,
    CommandIncomplete,
    CommandUnknown,

    ToggleBufferList,
    OpenSearch,
    FindFilePaletteToggle,
    PickerToggle,
}

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum KeybindActionBuffer {
    NextBuffer,
    PreviousBuffer,
    CloseBuffer,
}

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum KeybindDefaults {
    Up,
    Down,
    Left,
    Right,
    Select,
    Next,
    Prev,
    Escape,
}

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
    #[strum(serialize = "previous_entry")]
    PreviousEntry,
    #[strum(serialize = "next_entry")]
    NextEntry,

    // Buffer
    Buffer(KeybindActionBuffer),

    // Command line
    CommandLine(KeybindActionCommand),

    // General mode
    Navigation(KeybindDefaults),
}

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum ResolvedAction {
    #[strum(serialize = "keybind_{0}")]
    Keybind(KeybindAction),
    #[strum(serialize = "canvas_{0:?}")]
    Canvas(CanvasAction),
    Focus(FocusIntent),
}
