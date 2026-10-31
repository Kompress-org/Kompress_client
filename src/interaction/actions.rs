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

const GENERAL: &[&str] = &["general", "carry"];
const INTRO: &[&str] = &["intro"];
const COMMAND: &[&str] = &["command"];
const NOR: &[&str] = &["nor"];
const INTERACTION: &[&str] = &["general", "command", "palette", "picker", "carry"];

/// The name ↔ action table for `[keymap.*]` resolution and export. Every name the
/// old `resolve_action` understood is registered here. Where several names map to
/// one action (`force_quit`/`quit`), the first entry wins for export, so
/// list the canonical name first.
pub fn action_registry() -> tui_pages::ActionRegistry<ResolvedAction> {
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
            .modes(&["carry"]),
        BindableActionInfo::new(nav(KeybindDefaults::Prev), "focus_prev", "Previous field")
            .modes(&["carry"]),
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
            ResolvedAction::Keybind(K::ArchiveEntry),
            "archive_entry",
            "Archive the current table-row version",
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
            cmd(KeybindActionCommand::FormSearch),
            "form_search",
            "Open the current table search form",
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
    entries.push(
        BindableActionInfo::new(
            cmd(KeybindActionCommand::AcceptCompanyCompletion),
            "accept_company_completion",
            "Accept the selected company suggestion",
        )
        .modes(&["company_completion"]),
    );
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

/// The built-in fallback keymap: the universal bindings that keep the app usable
/// even with an empty `config.toml`. The library layers `[keymap.*]` config and
/// runtime rebinds on top via `BindingStore`. Mirrors the old
/// `system_defaults_for_keybinding_mode`.
pub fn builtin_defaults() -> anyhow::Result<InputRegistry<ResolvedAction>> {
    use KeybindAction as K;
    let mut reg = InputRegistry::empty();
    tui_pages::bind_helix_prompt_defaults(reg.map_mut("command"));
    tui_pages::bind_helix_general_defaults(reg.map_mut("carry"))?;
    let actions = action_registry();
    for (mode, bindings) in komp_app::builtin_keys::load().map_err(anyhow::Error::msg)? {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    use tui_pages::{BindingNotice, BindingStore, InputPipeline, PipelineResponse};

    #[test]
    fn builtin_bindings_match_original_table() {
        use KeybindAction as K;
        let nav = |d| ResolvedAction::Keybind(K::Navigation(d));
        let cmd = |c| ResolvedAction::Keybind(K::CommandLine(c));
        let intent = ResolvedAction::Intent;
        let mut expected = InputRegistry::empty();
        for (mode, key, action) in [
            ("company_completion", "tab", cmd(KeybindActionCommand::AcceptCompanyCompletion)),
            ("company_completion", "enter", intent(InteractionIntent::Select)),
            ("form_search", "ctrl+g", cmd(KeybindActionCommand::CancelFormSearch)),
            ("intro", "backspace", ResolvedAction::Keybind(K::IntroTableBackspace)),
            ("global", "space+d+p", cmd(KeybindActionCommand::FormSearch)),
            ("general", "up", nav(KeybindDefaults::Up)),
            ("general", "down", nav(KeybindDefaults::Down)),
            ("general", "left", nav(KeybindDefaults::Left)),
            ("general", "right", nav(KeybindDefaults::Right)),
            ("general", "enter", intent(InteractionIntent::Select)),
            ("general", "esc", intent(InteractionIntent::Exit)),
            ("general", "tab", intent(InteractionIntent::Move(InteractionMovement::Next))),
            ("general", "shift+tab", intent(InteractionIntent::Move(InteractionMovement::Previous))),
            ("command", "backspace", cmd(KeybindActionCommand::CommandBackspace)),
            ("palette", "tab", cmd(KeybindActionCommand::CommandAutocomplete)),
            ("palette", "up", nav(KeybindDefaults::Up)),
            ("palette", "down", nav(KeybindDefaults::Down)),
            ("picker", "up", nav(KeybindDefaults::Up)),
            ("picker", "down", nav(KeybindDefaults::Down)),
            ("picker", "enter", intent(InteractionIntent::Select)),
            ("picker", "tab", cmd(KeybindActionCommand::CommandAutocomplete)),
            ("carry", "ctrl+n", cmd(KeybindActionCommand::CarryNextAction)),
            ("carry", "ctrl+p", cmd(KeybindActionCommand::CarryPreviousAction)),
            ("carry", "r", cmd(KeybindActionCommand::CarryRule)),
            ("carry", "d", cmd(KeybindActionCommand::CarryDeleteRule)),
            ("carry", "/", cmd(KeybindActionCommand::CarrySearch)),
            ("command", "ctrl+n", intent(InteractionIntent::Move(InteractionMovement::Next))),
            ("command", "down", intent(InteractionIntent::Move(InteractionMovement::Next))),
            ("command", "ctrl+p", intent(InteractionIntent::Move(InteractionMovement::Previous))),
            ("command", "up", intent(InteractionIntent::Move(InteractionMovement::Previous))),
            ("command", "tab", cmd(KeybindActionCommand::CommandAutocomplete)),
            ("command", "shift+tab", cmd(KeybindActionCommand::CommandAutocompletePrevious)),
            ("command", "backtab", cmd(KeybindActionCommand::CommandAutocompletePrevious)),
            ("command", "enter", intent(InteractionIntent::Select)),
            ("command", "esc", intent(InteractionIntent::Exit)),
            ("command", "ctrl+c", intent(InteractionIntent::Exit)),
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
        for mode in ["nor", "ins", "sel"] {
            expected.map_mut(mode);
        }
        let actual = builtin_defaults().unwrap();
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
            BindingStore::with_user_config(&builtin_defaults().unwrap(), &config, &action_registry())
                .expect("binding store builds");
        let invalid: Vec<_> = report
            .notices
            .iter()
            .filter(|notice| matches!(notice, BindingNotice::InvalidEntry(_)))
            .collect();
        assert!(invalid.is_empty(), "unresolved keymap entries: {invalid:?}");
    }

    #[test]
    fn search_cancellation_and_completion_use_scoped_remappable_bindings() {
        let config: crate::config::binds::config::Config = toml::from_str(
            "[keybindings.form_search]\ncancel_form_search = [\"ctrl+y\"]\n[keybindings.company_completion]\naccept_company_completion = [\"ctrl+t\"]\n",
        ).unwrap();
        let (_, registry, _) = BindingStore::with_user_config(
            &builtin_defaults().unwrap(),
            &config.keybinding_config().unwrap(),
            &action_registry(),
        )
        .unwrap();
        let mut pipeline = InputPipeline::new(registry);
        for (mode, key, action) in [
            ("form_search", 'y', KeybindActionCommand::CancelFormSearch),
            (
                "company_completion",
                't',
                KeybindActionCommand::AcceptCompanyCompletion,
            ),
        ] {
            let event = KeyEvent::new(KeyCode::Char(key), KeyModifiers::CONTROL);
            assert_eq!(
                pipeline.process(event, &[mode], false),
                PipelineResponse::Execute(ResolvedAction::Keybind(KeybindAction::CommandLine(
                    action
                )))
            );
        }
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
            &builtin_defaults().unwrap(),
            &toml::from_str::<crate::config::binds::config::Config>("").unwrap().keybinding_config().unwrap(),
            &action_registry(),
        )
        .unwrap();
        let mut pipeline = InputPipeline::new(registry);
        assert_eq!(
            pipeline.process(KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()), &modes, true),
            PipelineResponse::Execute(ResolvedAction::Intent(InteractionIntent::Select))
        );

        let config: crate::config::binds::config::Config =
            toml::from_str("[keybindings.company_completion]\nselect = [\"ctrl+t\"]\n").unwrap();
        let (_, registry, _) = BindingStore::with_user_config(
            &builtin_defaults().unwrap(),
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
    fn form_search_waits_for_all_three_keys() {
        for source in ["", include_str!("../../default_config.toml")] {
            let config: crate::config::binds::config::Config = toml::from_str(source).unwrap();
            let (_, registry, _) = BindingStore::with_user_config(
                &builtin_defaults().unwrap(),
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
                    KeybindActionCommand::FormSearch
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
            toml::from_str("[keybindings.carry]\ncarry_rule = [\"x\"]\n").unwrap();
        let (_, registry, _) = BindingStore::with_user_config(
            &builtin_defaults().unwrap(),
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
            BindingStore::with_user_config(&builtin_defaults().unwrap(), &config, &action_registry())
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
    fn shipped_config_preserves_helix_prompt_bindings() {
        let raw = include_str!("../../default_config.toml");
        let client_config: crate::config::binds::config::Config =
            toml::from_str(raw).expect("config.toml parses into client Config");
        let config = client_config
            .keybinding_config()
            .expect("config.toml translates to tui-pages configuration");
        let (_store, registry, _report) =
            BindingStore::with_user_config(&builtin_defaults().unwrap(), &config, &action_registry())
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
