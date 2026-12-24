// src/interaction/action.rs

use crate::focus_manager::FocusIntent;
use strum_macros::Display;
use tui_pages::canvas::CanvasAction;

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum KeybindActionCommand {
    EnterCommandMode,
    CarryRule,
    CarryDeleteRule,
    CarryNextAction,
    CarryPreviousAction,
    CarrySearch,
    CarrySwitchScope,
    CommandBackspace,
    CommandAutocomplete,
    CommandAutocompletePrevious,

    ToggleBufferList,
    FindFilePaletteToggle,
    PickerToggle,
    PickerToggleCurrent,
    ToggleFilter,
    CancelFormSearch,
    FormFilter,
    ToggleGridView,
    KeybindingsPicker,
    Keybindings,
    Keys(crate::pages::keybindings::state::KeysAction),
    Print,
    OpenPreview(String),
    Accounting(crate::pages::accounting::AccountingAction),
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
    IntroTableDigit(u8),
    IntroTableBackspace,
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
    #[strum(serialize = "save_version")]
    SaveVersion,
    #[strum(serialize = "reset_calculated")]
    ResetCalculated,
    #[strum(serialize = "keep_amount")]
    KeepLedgerAmount,
    #[strum(serialize = "keep_difference")]
    KeepLedgerDifference,
    #[strum(serialize = "go_to_definition")]
    GoToDefinition,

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
    #[strum(serialize = "activate_{0:?}")]
    Activate(crate::focus_manager::PageButton),
    #[strum(serialize = "keybind_{0}")]
    Keybind(KeybindAction),
    #[strum(serialize = "canvas_{0:?}")]
    Canvas(CanvasAction),
    #[strum(serialize = "intent_{0:?}")]
    Intent(tui_pages::InteractionIntent),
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
            PromptAction::CompletionNext => KeybindActionCommand::CommandAutocomplete,
            PromptAction::CompletionPrevious => KeybindActionCommand::CommandAutocompletePrevious,
        };
        ResolvedAction::Keybind(KeybindAction::CommandLine(action))
    }
}

impl From<tui_pages::InteractionIntent> for ResolvedAction {
    fn from(intent: tui_pages::InteractionIntent) -> Self {
        Self::Intent(intent)
    }
}
