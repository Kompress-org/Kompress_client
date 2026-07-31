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
//! `KeybindingConfig::from_toml`), so the client doesn't special-case them.

use crate::interaction::action::{
    KeybindAction, KeybindActionBuffer, KeybindActionCommand, KeybindActionPane, KeybindDefaults,
    ResolvedAction,
};
use tui_pages::canvas::CanvasAction;
use tui_pages::keybindings::NavigationAction;
use tui_pages::{BindableActionInfo, InputRegistry, KeyChord, parse_binding};

/// Bridge the library's built-in [`NavigationAction`] vocabulary onto the
/// client's [`ResolvedAction`]. Required by the `keybindings_toml` builder bound;
/// the client supplies its own [`action_registry`], so these mappings are only a
/// fallback for the crate's default navigation registry.
impl From<NavigationAction> for ResolvedAction {
    fn from(value: NavigationAction) -> Self {
        use NavigationAction as N;
        let kb = match value {
            N::FocusNext => KeybindAction::Navigation(KeybindDefaults::Next),
            N::FocusPrev => KeybindAction::Navigation(KeybindDefaults::Prev),
            N::Activate => KeybindAction::Navigation(KeybindDefaults::Select),
            N::LeaveSection => KeybindAction::Navigation(KeybindDefaults::Escape),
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

const GENERAL: &[&str] = &["general"];
const COMMAND: &[&str] = &["command"];
const NOR: &[&str] = &["nor"];

/// The name ↔ action table for `[keymap.*]` resolution and export. Every name the
/// old `resolve_action` understood is registered here. Where several names map to
/// one action (`force_quit`/`quit`/`exit`), the first entry wins for export, so
/// list the canonical name first.
pub fn action_registry() -> tui_pages::ActionRegistry<ResolvedAction> {
    use KeybindAction as K;
    let nav = |d| ResolvedAction::Keybind(K::Navigation(d));
    let cmd = |c| ResolvedAction::Keybind(K::CommandLine(c));
    let buf = |b| ResolvedAction::Keybind(K::Buffer(b));
    let pane = |p| ResolvedAction::Keybind(K::Pane(p));

    let entries = vec![
        // --- General-mode navigation ---
        BindableActionInfo::new(nav(KeybindDefaults::Up), "nav_up", "Move up").modes(GENERAL),
        BindableActionInfo::new(nav(KeybindDefaults::Down), "nav_down", "Move down").modes(GENERAL),
        BindableActionInfo::new(nav(KeybindDefaults::Left), "nav_left", "Move left").modes(GENERAL),
        BindableActionInfo::new(nav(KeybindDefaults::Right), "nav_right", "Move right")
            .modes(GENERAL),
        BindableActionInfo::new(
            nav(KeybindDefaults::Select),
            "nav_select",
            "Activate / select",
        )
        .modes(GENERAL),
        BindableActionInfo::new(nav(KeybindDefaults::Next), "nav_next", "Focus next")
            .modes(GENERAL),
        BindableActionInfo::new(nav(KeybindDefaults::Prev), "nav_prev", "Focus previous")
            .modes(GENERAL),
        BindableActionInfo::new(
            nav(KeybindDefaults::Escape),
            "nav_esc",
            "Cancel / leave section",
        )
        .modes(GENERAL),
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
        BindableActionInfo::new(ResolvedAction::Keybind(K::ForceQuit), "exit", "Exit"),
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
            cmd(KeybindActionCommand::KeybindingsPicker),
            "keybindings_picker",
            "Show keybindings",
        ),
        BindableActionInfo::new(cmd(KeybindActionCommand::Print), "print", "Open print page"),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::EnterCommandMode),
            "enter_command_mode",
            "Enter command mode",
        ),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::ExitCommandMode),
            "exit_command_mode",
            "Leave command mode",
        )
        .modes(COMMAND),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CommandExecute),
            "command_execute",
            "Run the typed command",
        )
        .modes(COMMAND),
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
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CommandHistoryNext),
            "command_history_next",
            "Select the next command history entry",
        )
        .modes(COMMAND),
        BindableActionInfo::new(
            cmd(KeybindActionCommand::CommandHistoryPrevious),
            "command_history_previous",
            "Select the previous command history entry",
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
        // --- Canvas row-owner actions bindable from the keymap ---
        BindableActionInfo::new(
            ResolvedAction::Canvas(CanvasAction::TriggerSuggestions),
            "trigger_suggestions",
            "Open reference suggestions",
        ),
        BindableActionInfo::new(
            ResolvedAction::Canvas(CanvasAction::Rows(tui_pages::RowsAction::Select)),
            "rows_select",
            "Select the active row",
        ),
        BindableActionInfo::new(
            ResolvedAction::Canvas(CanvasAction::Rows(tui_pages::RowsAction::Exit)),
            "rows_exit",
            "Close the active rows",
        ),
    ];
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

/// The built-in fallback keymap: the universal bindings that keep the app usable
/// even with an empty `config.toml`. The library layers `[keymap.*]` config and
/// runtime rebinds on top via `BindingStore`. Mirrors the old
/// `system_defaults_for_keybinding_mode`.
pub fn builtin_defaults() -> InputRegistry<ResolvedAction> {
    use KeybindAction as K;
    let nav = |d| ResolvedAction::Keybind(K::Navigation(d));
    let cmd = |c| ResolvedAction::Keybind(K::CommandLine(c));
    let mut reg = InputRegistry::empty();

    // General navigation.
    bind(&mut reg, "general", "up", nav(KeybindDefaults::Up));
    bind(&mut reg, "general", "down", nav(KeybindDefaults::Down));
    bind(&mut reg, "general", "left", nav(KeybindDefaults::Left));
    bind(&mut reg, "general", "right", nav(KeybindDefaults::Right));
    bind(&mut reg, "general", "enter", nav(KeybindDefaults::Select));
    bind(&mut reg, "general", "esc", nav(KeybindDefaults::Escape));
    bind(&mut reg, "general", "tab", nav(KeybindDefaults::Next));
    bind(&mut reg, "general", "shift+tab", nav(KeybindDefaults::Prev));

    // Command mode.
    bind(
        &mut reg,
        "command",
        "backspace",
        cmd(KeybindActionCommand::CommandBackspace),
    );
    tui_pages::bind_helix_prompt_defaults(reg.map_mut("command"));

    // Palette overlay.
    bind(
        &mut reg,
        "palette",
        "tab",
        cmd(KeybindActionCommand::CommandAutocomplete),
    );
    bind(&mut reg, "palette", "up", nav(KeybindDefaults::Up));
    bind(&mut reg, "palette", "down", nav(KeybindDefaults::Down));

    // Picker overlay.
    bind(&mut reg, "picker", "up", nav(KeybindDefaults::Up));
    bind(&mut reg, "picker", "down", nav(KeybindDefaults::Down));
    bind(&mut reg, "picker", "enter", nav(KeybindDefaults::Select));
    bind(
        &mut reg,
        "picker",
        "tab",
        cmd(KeybindActionCommand::CommandAutocomplete),
    );

    // Canvas modal maps exist but stay empty: the canvas engine owns them.
    reg.map_mut("nor");
    reg.map_mut("ins");
    reg.map_mut("sel");

    reg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    use tui_pages::{
        BindingNotice, BindingStore, InputPipeline, KeybindingConfig, PipelineResponse,
    };

    /// Every `[keymap.*]` action name in the shipped `config.toml` must resolve
    /// through [`action_registry`] — otherwise the binding is silently dropped at
    /// startup. Guards the registry against drift from the config file.
    #[test]
    fn shipped_config_action_names_all_resolve() {
        let raw = include_str!("../../default_config.toml");
        let client_config: crate::config::binds::config::Config =
            toml::from_str(raw).expect("config.toml parses into client Config");
        let kb_toml = client_config
            .library_keybinding_toml()
            .expect("config.toml translates to library schema");
        let config = KeybindingConfig::from_toml(&kb_toml).expect("config.toml keymap parses");
        let (_store, _registry, report) =
            BindingStore::with_user_config(&builtin_defaults(), &config, &action_registry())
                .expect("binding store builds");
        let invalid: Vec<_> = report
            .notices
            .iter()
            .filter(|notice| matches!(notice, BindingNotice::InvalidEntry(_)))
            .collect();
        assert!(invalid.is_empty(), "unresolved keymap entries: {invalid:?}");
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
        let kb_toml = client_config.library_keybinding_toml().unwrap();
        let config = KeybindingConfig::from_toml(&kb_toml).unwrap();
        let (_store, registry, _report) =
            BindingStore::with_user_config(&builtin_defaults(), &config, &action_registry())
                .unwrap();
        let mut pipeline = InputPipeline::new(registry, 1000);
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
    fn shipped_config_preserves_helix_prompt_bindings() {
        let raw = include_str!("../../default_config.toml");
        let client_config: crate::config::binds::config::Config =
            toml::from_str(raw).expect("config.toml parses into client Config");
        let kb_toml = client_config
            .library_keybinding_toml()
            .expect("config.toml translates to library schema");
        let config = KeybindingConfig::from_toml(&kb_toml).expect("config.toml keymap parses");
        let (_store, registry, _report) =
            BindingStore::with_user_config(&builtin_defaults(), &config, &action_registry())
                .expect("binding store builds");
        let mut pipeline = InputPipeline::new(registry, 1000);
        let cases = [
            (
                KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL),
                KeybindActionCommand::CommandHistoryNext,
            ),
            (
                KeyEvent::new(KeyCode::Down, KeyModifiers::empty()),
                KeybindActionCommand::CommandHistoryNext,
            ),
            (
                KeyEvent::new(KeyCode::Tab, KeyModifiers::empty()),
                KeybindActionCommand::CommandAutocomplete,
            ),
            (
                KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT),
                KeybindActionCommand::CommandAutocompletePrevious,
            ),
            (
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                KeybindActionCommand::CommandExecute,
            ),
            (
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
                KeybindActionCommand::ExitCommandMode,
            ),
        ];

        for (key, command_action) in cases {
            assert_eq!(
                pipeline.process(key, &["command"], true),
                PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                    command_action
                )))
            );
        }
    }
}
