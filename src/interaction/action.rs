// src/interaction/action.rs

use crate::focus_manager::FocusIntent;
use strum_macros::Display;
use tui_pages::canvas::CanvasAction;

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum KeybindActionCommand {
    EnterCommandMode,
    ExitCommandMode,
    CommandExecute, // "Enter pressed" - gets intercepted by orchestrator
    CommandBackspace,
    CommandAutocomplete,
    CommandAutocompletePrevious,
    CommandHistoryNext,
    CommandHistoryPrevious,
    CommandIncomplete,
    CommandUnknown,

    ToggleBufferList,
    FindFilePaletteToggle,
    PickerToggle,
    PickerToggleCurrent,
    KeybindingsPicker,
    Print,
}

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum KeybindActionBuffer {
    NextBuffer,
    PreviousBuffer,
    CloseBuffer,
}

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum KeybindActionPane {
    SplitVertical,
    SplitHorizontal,
    ClosePane,
    FocusNextPane,
    FocusPrevPane,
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
    #[strum(serialize = "force_quit")]
    ForceQuit,
    #[strum(serialize = "save")]
    Save,
    #[strum(serialize = "save_and_next_entry")]
    SaveAndNextEntry,
    #[strum(serialize = "save_and_quit")]
    SaveAndQuit,
    #[strum(serialize = "revert")]
    Revert,
    #[strum(serialize = "revert_and_previous_entry")]
    RevertAndPreviousEntry,
    #[strum(serialize = "previous_entry")]
    PreviousEntry,
    #[strum(serialize = "next_entry")]
    NextEntry,
    #[strum(serialize = "delete_entry")]
    DeleteEntry,

    // Buffer
    Buffer(KeybindActionBuffer),

    // Panes
    Pane(KeybindActionPane),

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

impl From<CanvasAction> for ResolvedAction {
    fn from(action: CanvasAction) -> Self {
        ResolvedAction::Canvas(action)
    }
}

impl From<tui_pages::PromptAction> for ResolvedAction {
    fn from(action: tui_pages::PromptAction) -> Self {
        use tui_pages::PromptAction;

        let action = match action {
            PromptAction::HistoryNext => KeybindActionCommand::CommandHistoryNext,
            PromptAction::HistoryPrevious => KeybindActionCommand::CommandHistoryPrevious,
            PromptAction::CompletionNext => KeybindActionCommand::CommandAutocomplete,
            PromptAction::CompletionPrevious => {
                KeybindActionCommand::CommandAutocompletePrevious
            }
            PromptAction::Submit => KeybindActionCommand::CommandExecute,
            PromptAction::Close => KeybindActionCommand::ExitCommandMode,
        };
        ResolvedAction::Keybind(KeybindAction::CommandLine(action))
    }
}
