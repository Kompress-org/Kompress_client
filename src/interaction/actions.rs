// src/interaction/actions.rs
//!
//! The client's keybinding vocabulary, expressed for tui-pages' toml-driven
//! keybinding system. Two things live here:
//!
//!   * [`action_registry`] — the name ↔ [`ResolvedAction`] table the library
//!     uses to resolve `[keymap.*]` action *names* from `config.toml` (and to
//!     serialize them back). This replaces the old hand-rolled `resolve_action`.
//!   * [`builtin_defaults`] — the built-in fallback keymap layer (arrows, quit,
//!     command-mode, picker) the app falls back to when the config omits a
//!     binding. The library layers `[keymap.*]` config and runtime rebinds on
//!     top of it.
//!
//! Canvas *modal* editing (nor/ins/sel) is owned by the canvas engine, not the
//! keymap. The user binds it in the same `[keybindings.*]` config sections as
//! everything else; tui-pages recognizes canvas-action names in the modal
//! sections and routes them to the canvas layer itself (see
//! `KeybindingConfig::from_keymap_with_canvas_preset`), so the client doesn't
//! special-case them.

use crate::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, KeybindActionPane, KeybindDefaults,
    ResolvedAction,
};
use crate::pages::keybindings::state::KeysAction;
use kompress_app::key_functions::{FUNCTIONS, KeyFunction};
use tui_pages::keybindings::NavigationAction;
use tui_pages::{
    BindableActionInfo, InputRegistry, InteractionIntent, InteractionMovement, KeyChord,
    parse_binding,
};

/// Bridge the library's built-in [`NavigationAction`] vocabulary onto the
/// client's [`ResolvedAction`]. Required by the `keybindings_toml` builder bound;
/// the client supplies its own [`action_registry`], so these mappings are only a
/// fallback for the crate's default navigation registry.
impl From<NavigationAction> for ResolvedAction {
    fn from(value: NavigationAction) -> Self {
        use NavigationAction as N;
        let kb = match value {
            N::FocusUp => KeybindAction::Navigation(KeybindDefaults::Up),
            N::FocusDown => KeybindAction::Navigation(KeybindDefaults::Down),
            N::FocusLeft => KeybindAction::Navigation(KeybindDefaults::Left),
            N::FocusRight => KeybindAction::Navigation(KeybindDefaults::Right),
            N::FocusNext => KeybindAction::Navigation(KeybindDefaults::Next),
            N::FocusPrev => KeybindAction::Navigation(KeybindDefaults::Prev),
            N::Activate => return ResolvedAction::Intent(InteractionIntent::Select),
            N::LeaveSection => return ResolvedAction::Intent(InteractionIntent::Exit),
            N::Quit => KeybindAction::ForceQuit,
            N::NextBuffer => KeybindAction::Buffer(KeybindActionBuffer::NextBuffer),
            N::PrevBuffer => KeybindAction::Buffer(KeybindActionBuffer::PreviousBuffer),
            N::CloseBuffer => KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer),
            N::NextPane => KeybindAction::Pane(KeybindActionPane::FocusNextPane),
            N::PrevPane => KeybindAction::Pane(KeybindActionPane::FocusPrevPane),
            N::ClosePane => KeybindAction::Pane(KeybindActionPane::ClosePane),
            N::SplitVertical => KeybindAction::Pane(KeybindActionPane::SplitVertical),
            N::SplitHorizontal => KeybindAction::Pane(KeybindActionPane::SplitHorizontal),
        };
        ResolvedAction::Keybind(kb)
    }
}

/// The name ↔ action table for `[keymap.*]` resolution and export: the shared
/// function list, mapped onto what each function does here. Where several names
/// map to one action (`force_quit`/`quit`), the first entry wins for export.
pub fn action_registry() -> tui_pages::ActionRegistry<ResolvedAction> {
    let mut entries: Vec<_> = FUNCTIONS
        .iter()
        .filter_map(|info| {
            let action = client_action(info.function)?;
            Some(BindableActionInfo::new(action, info.name, info.description).modes(info.modes))
        })
        .collect();
    entries.push(carry_scope_binding());
    entries.extend(tui_pages::canvas::canvas_bindable_actions());
    tui_pages::ActionRegistry::from_entries(entries)
}

fn carry_scope_binding() -> BindableActionInfo<ResolvedAction> {
    BindableActionInfo::new(
        ResolvedAction::Keybind(KeybindAction::CommandLine(KeybindActionCommand::CarrySwitchScope)),
        "carry_switch_scope",
        "Switch carry scope",
    ).modes(&["carry"])
}

/// What a shared function does in the terminal client. `None` means the client
/// does not implement it yet.
fn client_action(function: KeyFunction) -> Option<ResolvedAction> {
    use crate::pages::accounting::AccountingAction;
    use KeybindAction as K;
    use KeybindActionCommand as C;
    use KeyFunction as F;
    let keybind = ResolvedAction::Keybind;
    let cmd = |c| ResolvedAction::Keybind(K::CommandLine(c));
    let nav = |d| ResolvedAction::Keybind(K::Navigation(d));
    let buf = |b| ResolvedAction::Keybind(K::Buffer(b));
    let pane = |p| ResolvedAction::Keybind(K::Pane(p));
    let intent = ResolvedAction::Intent;
    Some(match function {
        F::AccountingRefresh => cmd(C::Accounting(AccountingAction::Refresh)),
        F::AccountingReopen => cmd(C::Accounting(AccountingAction::Reopen)),
        F::AccountingClose => cmd(C::Accounting(AccountingAction::Close)),
        F::AccountingPeriods => cmd(C::Accounting(AccountingAction::Periods)),
        F::Accounting => cmd(C::Accounting(AccountingAction::Menu)),
        F::FocusNext => nav(KeybindDefaults::Next),
        F::FocusPrev => nav(KeybindDefaults::Prev),
        F::CarryNextAction => cmd(C::CarryNextAction),
        F::CarryPreviousAction => cmd(C::CarryPreviousAction),
        F::CarryRule => cmd(C::CarryRule),
        F::CarryDeleteRule => cmd(C::CarryDeleteRule),
        F::CarrySearch => cmd(C::CarrySearch),
        F::NavUp => nav(KeybindDefaults::Up),
        F::NavDown => nav(KeybindDefaults::Down),
        F::NavLeft => nav(KeybindDefaults::Left),
        F::NavRight => nav(KeybindDefaults::Right),
        F::MoveNext => intent(InteractionIntent::Move(InteractionMovement::Next)),
        F::MovePrevious => intent(InteractionIntent::Move(InteractionMovement::Previous)),
        F::Select => intent(InteractionIntent::Select),
        F::Exit => intent(InteractionIntent::Exit),
        F::ToggleSidebar => keybind(K::ToggleSidebar),
        F::ToggleBufferList => keybind(K::ToggleBufferList),
        F::Save => keybind(K::Save),
        F::SaveAndNextEntry => keybind(K::SaveAndNextEntry),
        F::ForceQuit | F::Quit => keybind(K::ForceQuit),
        F::SaveAndQuit => keybind(K::SaveAndQuit),
        F::Revert => keybind(K::Revert),
        F::RevertAndPreviousEntry => keybind(K::RevertAndPreviousEntry),
        F::PreviousEntry => keybind(K::PreviousEntry),
        F::NextEntry => keybind(K::NextEntry),
        F::DeleteEntry => keybind(K::DeleteEntry),
        F::SaveVersion => keybind(K::SaveVersion),
        F::GoToDefinition => keybind(K::GoToDefinition),
        F::FindFilePaletteToggle => cmd(C::FindFilePaletteToggle),
        F::PickerToggle => cmd(C::PickerToggle),
        F::PickerToggleCurrent => cmd(C::PickerToggleCurrent),
        F::ToggleFilter => cmd(C::ToggleFilter),
        F::FormFilter => cmd(C::FormFilter),
        F::ToggleGridView => cmd(C::ToggleGridView),
        F::KeybindingsPicker => cmd(C::KeybindingsPicker),
        F::KeysSearch => cmd(C::Keys(KeysAction::Search)),
        F::KeysProblems => cmd(C::Keys(KeysAction::Problems)),
        F::KeysConfig => cmd(C::Keys(KeysAction::Config)),
        F::KeysMode => cmd(C::Keys(KeysAction::Mode)),
        F::KeysClear => cmd(C::Keys(KeysAction::Clear)),
        F::KeysPress => cmd(C::Keys(KeysAction::Press)),
        F::Print => cmd(C::Print),
        F::EnterCommandMode => cmd(C::EnterCommandMode),
        F::CommandBackspace => cmd(C::CommandBackspace),
        F::CommandAutocomplete => cmd(C::CommandAutocomplete),
        F::CommandAutocompletePrevious => cmd(C::CommandAutocompletePrevious),
        F::NextBuffer => buf(KeybindActionBuffer::NextBuffer),
        F::PreviousBuffer => buf(KeybindActionBuffer::PreviousBuffer),
        F::CloseBuffer => buf(KeybindActionBuffer::CloseBuffer),
        F::SplitVertical => pane(KeybindActionPane::SplitVertical),
        F::SplitHorizontal => pane(KeybindActionPane::SplitHorizontal),
        F::ClosePane => pane(KeybindActionPane::ClosePane),
        F::FocusNextPane => pane(KeybindActionPane::FocusNextPane),
        F::FocusPrevPane => pane(KeybindActionPane::FocusPrevPane),
        F::IntroTableDigit(digit) => keybind(K::IntroTableDigit(digit)),
        F::IntroTableBackspace => keybind(K::IntroTableBackspace),
        F::CancelFormSearch => cmd(C::CancelFormSearch),
        F::ChooseRate
        | F::Refresh
        | F::RecordPanel
        | F::EditField
        | F::ConfirmYes
        | F::ConfirmNo
        | F::Magnify
        | F::MagnifyIn
        | F::MagnifyOut => {
            return None;
        }
    })
}

/// The registry as it was written by hand, kept to prove the shared list rebuilds it exactly.
#[cfg(test)]
fn original_registry() -> tui_pages::ActionRegistry<ResolvedAction> {
    const GENERAL: &[&str] = &["general", "carry"];
    const INTRO: &[&str] = &["intro"];
    const COMMAND: &[&str] = &["command"];
    const NOR: &[&str] = &["nor"];
    const INTERACTION: &[&str] = &["general", "command", "palette", "picker", "carry"];
    use KeybindAction as K;
    let nav = |d| ResolvedAction::Keybind(K::Navigation(d));
    let cmd = |c| ResolvedAction::Keybind(K::CommandLine(c));
    let buf = |b| ResolvedAction::Keybind(K::Buffer(b));
    let pane = |p| ResolvedAction::Keybind(K::Pane(p));
    let intent = ResolvedAction::Intent;

    let mut entries = vec![
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Accounting(
                crate::pages::accounting::AccountingAction::Refresh,
            )),
            "accounting_refresh",
            "Refresh accounting",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Accounting(
                crate::pages::accounting::AccountingAction::Reopen,
            )),
            "accounting_reopen",
            "Reopen accounting period",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Accounting(
                crate::pages::accounting::AccountingAction::Close,
            )),
            "accounting_close",
            "Review period closing",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Accounting(
                crate::pages::accounting::AccountingAction::Periods,
            )),
            "accounting_periods",
            "Select accounting period",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Accounting(
                crate::pages::accounting::AccountingAction::Menu,
            )),
            "accounting",
            "Open accounting actions",
        ),
        BindableActionInfo::new(nav(KeybindDefaults::Next), "focus_next", "Next field")
            .modes(GENERAL),
        BindableActionInfo::new(nav(KeybindDefaults::Prev), "focus_prev", "Previous field")
            .modes(GENERAL),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CarryNextAction),
            "carry_next_action",
            "Next carry action",
        )
        .modes(&["carry"]),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CarryPreviousAction),
            "carry_previous_action",
            "Previous carry action",
        )
        .modes(&["carry"]),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CarryRule),
            "carry_rule",
            "Choose carry rule",
        )
        .modes(&["carry"]),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CarryDeleteRule),
            "carry_delete_rule",
            "Delete carry rule",
        )
        .modes(&["carry"]),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CarrySearch),
            "carry_search",
            "Find carry field",
        )
        .modes(&["carry"]),
        // --- General-mode navigation ---
        BindableActionInfo::new(nav(KeybindDefaults::Up), "nav_up", "Move up").modes(GENERAL),
        BindableActionInfo::new(nav(KeybindDefaults::Down), "nav_down", "Move down").modes(GENERAL),
        BindableActionInfo::new(nav(KeybindDefaults::Left), "nav_left", "Move left").modes(GENERAL),
        BindableActionInfo::new(nav(KeybindDefaults::Right), "nav_right", "Move right")
            .modes(GENERAL),
        BindableActionInfo::new(
            intent(InteractionIntent::Move(InteractionMovement::Next)),
            "move_next",
            "Move to the next item in the active context",
        )
        .modes(INTERACTION),
        BindableActionInfo::new(
            intent(InteractionIntent::Move(InteractionMovement::Previous)),
            "move_previous",
            "Move to the previous item in the active context",
        )
        .modes(INTERACTION),
        BindableActionInfo::new(
            intent(InteractionIntent::Select),
            "select",
            "Select in the active context",
        )
        .modes(&["general", "command", "palette", "picker", "carry", "company_completion"]),
        BindableActionInfo::new(
            intent(InteractionIntent::Exit),
            "exit",
            "Exit the active context",
        )
        .modes(INTERACTION),
        // --- Global app actions ---
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::ToggleSidebar),
            "toggle_sidebar",
            "Show/hide the sidebar",
        ),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::ToggleBufferList),
            "toggle_buffer_list",
            "Show/hide the buffer list",
        ),
        BindableActionInfo::new(ResolvedAction::Keybind(K::Save), "save", "Save"),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::SaveAndNextEntry),
            "save_and_next_entry",
            "Save and go to next entry",
        )
        .modes(NOR),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::ForceQuit),
            "force_quit",
            "Quit without saving",
        ),
        BindableActionInfo::new(ResolvedAction::Keybind(K::ForceQuit), "quit", "Quit"),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::SaveAndQuit),
            "save_and_quit",
            "Save and quit",
        ),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::Revert),
            "revert",
            "Revert changes",
        ),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::RevertAndPreviousEntry),
            "revert_and_previous_entry",
            "Revert and go to previous entry",
        )
        .modes(NOR),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::PreviousEntry),
            "previous_entry",
            "Previous entry",
        )
        .modes(NOR),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::NextEntry),
            "next_entry",
            "Next entry",
        )
        .modes(NOR),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::DeleteEntry),
            "delete_entry",
            "Delete entry",
        )
        .modes(NOR),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::SaveVersion),
            "save_version",
            "Save the current table-row version",
        )
        .modes(NOR),
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::GoToDefinition),
            "go_to_definition",
            "Go to the table this reference field points at",
        )
        .modes(NOR),
        // --- Command line / overlays ---
        BindableActionInfo::new(
            cmd(KeybindActionCommand::FindFilePaletteToggle),
            "find_file_palette_toggle",
            "Toggle the find-file palette",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::PickerToggle),
            "picker_toggle",
            "Toggle the picker",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::PickerToggleCurrent),
            "picker_toggle_current",
            "Toggle the picker on the current item",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::ToggleFilter),
            "toggle_filter",
            "Turn the form filter on (fill in fields) or off",
        )
        .modes(NOR),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::FormFilter),
            "filter",
            "Apply the last current-table picker search as a form filter",
        )
        .modes(NOR),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::ToggleGridView),
            "toggle_grid_view",
            "Toggle the editable table grid",
        )
        .modes(NOR),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::KeybindingsPicker),
            "keybindings_picker",
            "Show keybindings",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Keys(KeysAction::Search)),
            "keys_search",
            "Search bindings",
        )
        .modes(&["keybindings"]),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Keys(KeysAction::Problems)),
            "keys_problems",
            "Toggle problems",
        )
        .modes(&["keybindings"]),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Keys(KeysAction::Config)),
            "keys_config",
            "Toggle my config",
        )
        .modes(&["keybindings"]),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Keys(KeysAction::Mode)),
            "keys_mode",
            "Cycle mode",
        )
        .modes(&["keybindings"]),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Keys(KeysAction::Clear)),
            "keys_clear",
            "Clear filters",
        )
        .modes(&["keybindings"]),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::Keys(KeysAction::Press)),
            "keys_press",
            "Press a key",
        )
        .modes(&["keybindings"]),
        BindableActionInfo::new(cmd(KeybindActionCommand::Print), "print", "Open print page"),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::EnterCommandMode),
            "enter_command_mode",
            "Enter command mode",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CommandBackspace),
            "command_backspace",
            "Delete a character in command mode",
        )
        .modes(COMMAND),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CommandAutocomplete),
            "command_autocomplete",
            "Autocomplete in command mode / pickers",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CommandAutocompletePrevious),
            "command_autocomplete_previous",
            "Select the previous command completion",
        )
        .modes(COMMAND),
        // --- Buffers ---
        BindableActionInfo::new(
            buf(KeybindActionBuffer::NextBuffer),
            "next_buffer",
            "Next buffer",
        ),
        BindableActionInfo::new(
            buf(KeybindActionBuffer::PreviousBuffer),
            "previous_buffer",
            "Previous buffer",
        ),
        BindableActionInfo::new(
            buf(KeybindActionBuffer::CloseBuffer),
            "close_buffer",
            "Close buffer",
        ),
        // --- Panes ---
        BindableActionInfo::new(
            pane(KeybindActionPane::SplitVertical),
            "split_vertical",
            "Split the pane vertically",
        ),
        BindableActionInfo::new(
            pane(KeybindActionPane::SplitHorizontal),
            "split_horizontal",
            "Split the pane horizontally",
        ),
        BindableActionInfo::new(
            pane(KeybindActionPane::ClosePane),
            "close_pane",
            "Close the pane",
        ),
        BindableActionInfo::new(
            pane(KeybindActionPane::FocusNextPane),
            "focus_next_pane",
            "Focus the next pane",
        ),
        BindableActionInfo::new(
            pane(KeybindActionPane::FocusPrevPane),
            "focus_prev_pane",
            "Focus the previous pane",
        ),
    ];
    for (digit, name) in [
        (0, "intro_table_0"),
        (1, "intro_table_1"),
        (2, "intro_table_2"),
        (3, "intro_table_3"),
        (4, "intro_table_4"),
        (5, "intro_table_5"),
        (6, "intro_table_6"),
        (7, "intro_table_7"),
        (8, "intro_table_8"),
        (9, "intro_table_9"),
    ] {
        entries.push(
            BindableActionInfo::new(
                ResolvedAction::Keybind(K::IntroTableDigit(digit)),
                name,
                "Enter a table number on the intro page",
            )
            .modes(INTRO),
        );
    }
    entries.push(
        BindableActionInfo::new(
            ResolvedAction::Keybind(K::IntroTableBackspace),
            "intro_table_backspace",
            "Delete the last intro table-number digit",
        )
        .modes(INTRO),
    );
    entries.push(
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CancelFormSearch),
            "cancel_form_search",
            "Cancel the active form search",
        )
        .modes(&["form_search"]),
    );
    entries.push(carry_scope_binding());
    entries.extend(tui_pages::canvas::canvas_bindable_actions());
    tui_pages::ActionRegistry::from_entries(entries)
}

fn bind(
    registry: &mut InputRegistry<ResolvedAction>,
    mode: &str,
    keys: &str,
    action: ResolvedAction,
) {
    let seq: Vec<KeyChord> = parse_binding(keys);
    if !seq.is_empty() {
        registry.map_mut(mode).bind(seq, action);
    }
}

/// The built-in fallback keymap: the chosen preset's keys plus the application's own,
/// which keep the app usable even with an empty `config.toml`. The library layers
/// `[keymap.*]` config and runtime rebinds on top via `BindingStore`. The application's
/// keys are bound last, so they win where a preset wants the same key in that section.
pub fn builtin_defaults(
    preset: tui_pages::BuiltinNavigationPreset,
) -> anyhow::Result<InputRegistry<ResolvedAction>> {
    use KeybindAction as K;
    let mut reg = InputRegistry::empty();
    for mode in ["command", "palette", "picker"] {
        tui_pages::bind_prompt_defaults(preset, reg.map_mut(mode));
    }
    for mode in ["general", "carry"] {
        tui_pages::bind_builtin_general_defaults(preset, reg.map_mut(mode))?;
    }
    let actions = action_registry();
    for (mode, bindings) in kompress_app::builtin_keys::load().map_err(anyhow::Error::msg)? {
        for (name, keys) in bindings {
            let action = actions.resolve(&name)
                .ok_or_else(|| anyhow::anyhow!("Unknown built-in action: {mode}.{name}"))?;
            for key in keys {
                bind(&mut reg, &mode, &key, action.clone());
            }
        }
    }
    for digit in 0..=9 {
        bind(
            &mut reg,
            "intro",
            &digit.to_string(),
            ResolvedAction::Keybind(K::IntroTableDigit(digit)),
        );
    }

    // Canvas modal maps exist but stay empty: the canvas engine owns them.
    reg.map_mut("nor");
    reg.map_mut("ins");
    reg.map_mut("sel");

    Ok(reg)
}

/// The `common` exit key follows the `general` one unless the config names its own.
pub fn exit_inheritance() -> tui_pages::keybindings::KeybindingInheritance<ResolvedAction> {
    let exit = ResolvedAction::Intent(InteractionIntent::Exit);
    tui_pages::keybindings::KeybindingInheritance::new(
        tui_pages::ModeId::borrowed("common"),
        exit.clone(),
        tui_pages::ModeId::borrowed("general"),
        exit,
    )
}

/// The same resolved keys the runtime builds from this config, for reading.
pub fn binding_store(
    config: &crate::config::binds::Config,
    keybinding_config: &tui_pages::KeybindingConfig,
    registry: &tui_pages::ActionRegistry<ResolvedAction>,
) -> anyhow::Result<(
    tui_pages::BindingStore<ResolvedAction>,
    tui_pages::InputRegistry<ResolvedAction>,
    tui_pages::KeybindingReport<ResolvedAction>,
)> {
    Ok(tui_pages::BindingStore::with_user_config_and_inheritances(
        &builtin_defaults(config.editor.keybinding_mode.navigation_preset())?,
        keybinding_config,
        registry,
        [exit_inheritance()],
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    use tui_pages::{BindingNotice, BindingStore, InputPipeline, PipelineResponse};

    #[test]
    fn shared_function_list_builds_the_original_registry() {
        assert_eq!(action_registry(), original_registry());
    }

    #[test]
    fn builtin_bindings_match_original_table() {
        use KeybindAction as K;
        let nav = |d| ResolvedAction::Keybind(K::Navigation(d));
        let cmd = |c| ResolvedAction::Keybind(K::CommandLine(c));
        let intent = ResolvedAction::Intent;
        let mut expected = InputRegistry::empty();
        for (mode, key, action) in [
            ("keybindings", "/", cmd(KeybindActionCommand::Keys(KeysAction::Search))),
            ("keybindings", "p", cmd(KeybindActionCommand::Keys(KeysAction::Problems))),
            ("keybindings", "c", cmd(KeybindActionCommand::Keys(KeysAction::Config))),
            ("keybindings", "m", cmd(KeybindActionCommand::Keys(KeysAction::Mode))),
            ("keybindings", "x", cmd(KeybindActionCommand::Keys(KeysAction::Clear))),
            ("keybindings", "f", cmd(KeybindActionCommand::Keys(KeysAction::Press))),
            ("company_completion", "enter", intent(InteractionIntent::Select)),
            ("company_completion", "tab", intent(InteractionIntent::Select)),
            ("form_search", "ctrl+g", cmd(KeybindActionCommand::CancelFormSearch)),
            ("intro", "backspace", ResolvedAction::Keybind(K::IntroTableBackspace)),
            ("general", "j", nav(KeybindDefaults::Down)),
            ("general", "down", nav(KeybindDefaults::Down)),
            ("general", "k", nav(KeybindDefaults::Up)),
            ("general", "up", nav(KeybindDefaults::Up)),
            ("general", "h", nav(KeybindDefaults::Left)),
            ("general", "left", nav(KeybindDefaults::Left)),
            ("general", "l", nav(KeybindDefaults::Right)),
            ("general", "right", nav(KeybindDefaults::Right)),
            ("general", "end", nav(KeybindDefaults::Next)),
            ("general", "tab", nav(KeybindDefaults::Next)),
            ("general", "home", nav(KeybindDefaults::Prev)),
            ("general", "shift+tab", nav(KeybindDefaults::Prev)),
            ("general", "backtab", nav(KeybindDefaults::Prev)),
            ("general", "enter", intent(InteractionIntent::Select)),
            ("general", "esc", intent(InteractionIntent::Exit)),
            ("command", "backspace", cmd(KeybindActionCommand::CommandBackspace)),
            ("carry", "ctrl+n", cmd(KeybindActionCommand::CarryNextAction)),
            ("carry", "ctrl+p", cmd(KeybindActionCommand::CarryPreviousAction)),
            ("carry", "r", cmd(KeybindActionCommand::CarryRule)),
            ("carry", "d", cmd(KeybindActionCommand::CarryDeleteRule)),
            ("carry", "/", cmd(KeybindActionCommand::CarrySearch)),
            ("carry", "j", nav(KeybindDefaults::Down)),
            ("carry", "down", nav(KeybindDefaults::Down)),
            ("carry", "k", nav(KeybindDefaults::Up)),
            ("carry", "up", nav(KeybindDefaults::Up)),
            ("carry", "h", nav(KeybindDefaults::Left)),
            ("carry", "left", nav(KeybindDefaults::Left)),
            ("carry", "l", nav(KeybindDefaults::Right)),
            ("carry", "right", nav(KeybindDefaults::Right)),
            ("carry", "end", nav(KeybindDefaults::Next)),
            ("carry", "tab", nav(KeybindDefaults::Next)),
            ("carry", "home", nav(KeybindDefaults::Prev)),
            ("carry", "shift+tab", nav(KeybindDefaults::Prev)),
            ("carry", "backtab", nav(KeybindDefaults::Prev)),
            ("carry", "enter", intent(InteractionIntent::Select)),
            ("carry", "esc", intent(InteractionIntent::Exit)),
            ("intro", "0", ResolvedAction::Keybind(K::IntroTableDigit(0))),
            ("intro", "1", ResolvedAction::Keybind(K::IntroTableDigit(1))),
            ("intro", "2", ResolvedAction::Keybind(K::IntroTableDigit(2))),
            ("intro", "3", ResolvedAction::Keybind(K::IntroTableDigit(3))),
            ("intro", "4", ResolvedAction::Keybind(K::IntroTableDigit(4))),
            ("intro", "5", ResolvedAction::Keybind(K::IntroTableDigit(5))),
            ("intro", "6", ResolvedAction::Keybind(K::IntroTableDigit(6))),
            ("intro", "7", ResolvedAction::Keybind(K::IntroTableDigit(7))),
            ("intro", "8", ResolvedAction::Keybind(K::IntroTableDigit(8))),
            ("intro", "9", ResolvedAction::Keybind(K::IntroTableDigit(9))),
        ] {
            bind(&mut expected, mode, key, action);
        }
        for mode in ["command", "palette", "picker"] {
            for (key, action) in [
                ("ctrl+n", intent(InteractionIntent::Move(InteractionMovement::Next))),
                ("down", intent(InteractionIntent::Move(InteractionMovement::Next))),
                ("ctrl+p", intent(InteractionIntent::Move(InteractionMovement::Previous))),
                ("up", intent(InteractionIntent::Move(InteractionMovement::Previous))),
                ("tab", cmd(KeybindActionCommand::CommandAutocomplete)),
                ("shift+tab", cmd(KeybindActionCommand::CommandAutocompletePrevious)),
                ("backtab", cmd(KeybindActionCommand::CommandAutocompletePrevious)),
                ("enter", intent(InteractionIntent::Select)),
                ("esc", intent(InteractionIntent::Exit)),
                ("ctrl+c", intent(InteractionIntent::Exit)),
            ] {
                bind(&mut expected, mode, key, action);
            }
        }
        for mode in ["nor", "ins", "sel"] {
            expected.map_mut(mode);
        }
        let actual = builtin_defaults(tui_pages::BuiltinNavigationPreset::Helix).unwrap();
        assert_eq!(actual.maps.len(), expected.maps.len());
        for (mode, map) in &expected.maps {
            assert_eq!(actual.maps[mode].bindings, map.bindings, "{mode}");
        }
    }

    /// Every `[keymap.*]` action name in the shipped `config.toml` must resolve
    /// through [`action_registry`] — otherwise the binding is silently dropped at
    /// startup. Guards the registry against drift from the config file.
    #[test]
    fn shipped_config_action_names_all_resolve() {
        let raw = include_str!("../../default_config.toml");
        let client_config: crate::config::binds::config::Config =
            toml::from_str(raw).expect("config.toml parses into client Config");
        let config = client_config
            .keybinding_config()
            .expect("config.toml translates to tui-pages configuration");
        let (_store, _registry, report) =
            BindingStore::with_user_config(&builtin_defaults(tui_pages::BuiltinNavigationPreset::Helix).unwrap(), &config, &action_registry())
                .expect("binding store builds");
        let invalid: Vec<_> = report
            .notices
            .iter()
            .filter(|notice| matches!(notice, BindingNotice::InvalidEntry(_)))
            .collect();
        assert!(invalid.is_empty(), "unresolved keymap entries: {invalid:?}");
    }

    #[test]
    fn search_cancellation_uses_a_scoped_remappable_binding() {
        let config: crate::config::binds::config::Config = toml::from_str(
            "[keybindings.form_search]\ncancel_form_search = [\"ctrl+y\"]\n",
        ).unwrap();
        let (_, registry, _) = BindingStore::with_user_config(
            &builtin_defaults(tui_pages::BuiltinNavigationPreset::Helix).unwrap(),
            &config.keybinding_config().unwrap(),
            &action_registry(),
        )
        .unwrap();
        let mut pipeline = InputPipeline::new(registry);
        let event = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL);
        assert_eq!(
            pipeline.process(event, &["form_search"], false),
            PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::CancelFormSearch
            )))
        );
        let event = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL);
        assert!(!matches!(
            pipeline.process(event, &["global"], false),
            PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::CancelFormSearch
            )))
        ));
    }

    #[test]
    fn enter_selects_a_company_suggestion_and_can_be_remapped() {
        let modes = ["company_completion", "ins", "common", "global"];
        let (_, registry, _) = BindingStore::with_user_config(
            &builtin_defaults(tui_pages::BuiltinNavigationPreset::Helix).unwrap(),
            &toml::from_str::<crate::config::binds::config::Config>("").unwrap().keybinding_config().unwrap(),
            &action_registry(),
        )
        .unwrap();
        let mut pipeline = InputPipeline::new(registry);
        for code in [KeyCode::Enter, KeyCode::Tab] {
            assert_eq!(
                pipeline.process(KeyEvent::new(code, KeyModifiers::empty()), &modes, true),
                PipelineResponse::Execute(ResolvedAction::Intent(InteractionIntent::Select))
            );
        }

        let config: crate::config::binds::config::Config =
            toml::from_str("[keybindings.company_completion]\nselect = [\"ctrl+t\"]\n").unwrap();
        let (_, registry, _) = BindingStore::with_user_config(
            &builtin_defaults(tui_pages::BuiltinNavigationPreset::Helix).unwrap(),
            &config.keybinding_config().unwrap(),
            &action_registry(),
        )
        .unwrap();
        let mut pipeline = InputPipeline::new(registry);
        assert_eq!(
            pipeline.process(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL), &modes, true),
            PipelineResponse::Execute(ResolvedAction::Intent(InteractionIntent::Select))
        );
    }

    #[test]
    fn toggle_filter_waits_for_all_three_keys() {
        for source in [include_str!("../../default_config.toml")] {
            let config: crate::config::binds::config::Config = toml::from_str(source).unwrap();
            let (_, registry, _) = BindingStore::with_user_config(
                &builtin_defaults(tui_pages::BuiltinNavigationPreset::Helix).unwrap(),
                &config.keybinding_config().unwrap(),
                &action_registry(),
            )
            .unwrap();
            let mut pipeline = InputPipeline::new(registry);
            let modes = ["nor", "common", "general", "global"];
            for key in [' ', 'd'] {
                assert!(
                    matches!(
                        pipeline.process(
                            KeyEvent::new(KeyCode::Char(key), KeyModifiers::empty()),
                            &modes,
                            false
                        ),
                        PipelineResponse::Wait(_)
                    ),
                    "search must not execute at {key:?}"
                );
            }
            assert_eq!(
                pipeline.process(
                    KeyEvent::new(KeyCode::Char('p'), KeyModifiers::empty()),
                    &modes,
                    false
                ),
                PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::ToggleFilter
                )))
            );
        }
    }

    #[test]
    fn action_macros_can_resolve_client_and_canvas_actions() {
        let macros = tui_pages::ActionMacroRegistry::from_toml(
            "[macros]\nsaveandundo = [\"save\", \"undo\"]\n",
            &action_registry(),
        )
        .unwrap();

        assert_eq!(macros.actions("saveandundo").unwrap().count(), 2);
    }

    #[test]
    fn carry_bindings_separate_navigation_and_support_overrides() {
        let config: crate::config::binds::config::Config =
            toml::from_str("[keybindings.carry]\ncarry_rule = [\"x\"]\ncarry_switch_scope = [\"y\"]\n").unwrap();
        let (_, registry, _) = BindingStore::with_user_config(
            &builtin_defaults(tui_pages::BuiltinNavigationPreset::Helix).unwrap(),
            &config.keybinding_config().unwrap(),
            &action_registry(),
        )
        .unwrap();
        let mut pipeline = InputPipeline::new(registry);
        for (key, modifiers, expected) in [
            (
                'j',
                KeyModifiers::empty(),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Down)),
            ),
            (
                'l',
                KeyModifiers::empty(),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Right)),
            ),
            (
                'h',
                KeyModifiers::empty(),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Left)),
            ),
            (
                'k',
                KeyModifiers::empty(),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Up)),
            ),
            (
                'n',
                KeyModifiers::CONTROL,
                ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CarryNextAction,
                )),
            ),
            (
                'x',
                KeyModifiers::empty(),
                ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CarryRule,
                )),
            ),
            (
                'd',
                KeyModifiers::empty(),
                ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CarryDeleteRule,
                )),
            ),
            (
                '/',
                KeyModifiers::empty(),
                ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CarrySearch,
                )),
            ),
            (
                'y',
                KeyModifiers::empty(),
                ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CarrySwitchScope,
                )),
            ),
        ] {
            assert_eq!(
                pipeline.process(
                    KeyEvent::new(KeyCode::Char(key), modifiers),
                    &["carry"],
                    false
                ),
                PipelineResponse::Execute(expected)
            );
        }
        assert!(matches!(
            pipeline.process(
                KeyEvent::new(KeyCode::Char('j'), KeyModifiers::empty()),
                &["picker"],
                true
            ),
            PipelineResponse::Type(_)
        ));
    }

    #[test]
    fn picker_colon_ignores_global_enter_command_binding() {
        let client_config: crate::config::binds::config::Config = toml::from_str(
            r#"
[keybindings]
enter_command_mode = [":"]
"#,
        )
        .unwrap();
        let config = client_config.keybinding_config().unwrap();
        let (_store, registry, _report) =
            BindingStore::with_user_config(&builtin_defaults(tui_pages::BuiltinNavigationPreset::Helix).unwrap(), &config, &action_registry())
                .unwrap();
        let mut pipeline = InputPipeline::new(registry);
        let event = KeyEvent {
            code: KeyCode::Char(':'),
            modifiers: KeyModifiers::empty(),
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        };

        let response = pipeline.process(event, &["picker"], true);

        assert!(matches!(
            response,
            PipelineResponse::Type(chord) if chord.code == KeyCode::Char(':')
        ));
    }

    #[test]
    fn shared_keys_come_from_the_chosen_preset() {
        use tui_pages::BuiltinNavigationPreset as P;
        let exit = ResolvedAction::Intent(InteractionIntent::Exit);
        let press = |preset, code, modifiers, modes: &[&str], text| {
            InputPipeline::new(builtin_defaults(preset).unwrap())
                .process(KeyEvent::new(code, modifiers), modes, text)
        };
        let ctrl = KeyModifiers::CONTROL;
        let none = KeyModifiers::empty();
        assert_eq!(
            press(P::Emacs, KeyCode::Char('g'), ctrl, &["picker"], true),
            PipelineResponse::Execute(exit.clone())
        );
        assert_eq!(
            press(P::Helix, KeyCode::Char('c'), ctrl, &["picker"], true),
            PipelineResponse::Execute(exit.clone())
        );
        assert_ne!(
            press(P::Vscode, KeyCode::Char('c'), ctrl, &["picker"], true),
            PipelineResponse::Execute(exit.clone())
        );
        assert_eq!(
            press(P::Emacs, KeyCode::Char('g'), ctrl, &["general"], false),
            PipelineResponse::Execute(exit)
        );
        assert_eq!(
            press(P::Vim, KeyCode::Char('h'), none, &["general"], false),
            PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Left)))
        );
        for preset in [P::Vim, P::Helix, P::Emacs, P::Vscode] {
            assert!(
                matches!(
                    press(preset, KeyCode::Char('k'), none, &["picker", "general"], true),
                    PipelineResponse::Type(_)
                ),
                "{preset}: letters are typed in a text section"
            );
            for (code, direction) in [
                (KeyCode::Left, KeybindDefaults::Left),
                (KeyCode::Right, KeybindDefaults::Right),
            ] {
                assert_eq!(
                    press(preset, code, none, &["carry"], false),
                    PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::Navigation(direction))),
                    "{preset}: carry switches step"
                );
            }
        }
        // Carry's own key wins over emacs wanting ctrl+n for next field.
        assert_eq!(
            press(P::Emacs, KeyCode::Char('n'), ctrl, &["carry"], false),
            PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::CarryNextAction
            )))
        );
    }

    #[test]
    fn shipped_config_preserves_helix_prompt_bindings() {
        let raw = include_str!("../../default_config.toml");
        let client_config: crate::config::binds::config::Config =
            toml::from_str(raw).expect("config.toml parses into client Config");
        let config = client_config
            .keybinding_config()
            .expect("config.toml translates to tui-pages configuration");
        let (_store, registry, _report) =
            BindingStore::with_user_config(&builtin_defaults(tui_pages::BuiltinNavigationPreset::Helix).unwrap(), &config, &action_registry())
                .expect("binding store builds");
        let mut pipeline = InputPipeline::new(registry);
        let cases = [
            (
                KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL),
                ResolvedAction::Intent(InteractionIntent::Move(InteractionMovement::Next)),
            ),
            (
                KeyEvent::new(KeyCode::Down, KeyModifiers::empty()),
                ResolvedAction::Intent(InteractionIntent::Move(InteractionMovement::Next)),
            ),
            (
                KeyEvent::new(KeyCode::Tab, KeyModifiers::empty()),
                ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CommandAutocomplete,
                )),
            ),
            (
                KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT),
                ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CommandAutocompletePrevious,
                )),
            ),
            (
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                ResolvedAction::Intent(InteractionIntent::Select),
            ),
            (
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
                ResolvedAction::Intent(InteractionIntent::Exit),
            ),
        ];

        for (key, expected) in cases {
            assert_eq!(
                pipeline.process(key, &["command"], true),
                PipelineResponse::Execute(expected)
            );
        }
    }
}
