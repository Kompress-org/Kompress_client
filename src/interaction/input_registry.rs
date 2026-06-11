// src/interaction/input_registry.rs
use crate::interaction::action::KeybindAction;
use crate::interaction::action::KeybindActionBuffer;
use crate::interaction::action::KeybindActionCommand;
use crate::interaction::action::KeybindActionPane;
use crate::interaction::action::KeybindDefaults;
use crate::interaction::action::ResolvedAction;
use crate::config::binds::config::EditorKeybindingMode;
use crossterm::event::KeyCode;
use crossterm::event::KeyModifiers;
use std::collections::HashMap;
use tui_pages::canvas::AppMode;
use tui_pages::canvas::CanvasAction;
use tui_pages::canvas::CanvasKeyAction;
use tui_pages::canvas::CanvasKeyBindings;
use tui_pages::canvas::CanvasKeybindingProfile;
use tui_pages::KeyChord;
use tui_pages::parse_binding;
use tui_pages::{
    analyze_keymap_bindings, BindingCatalog, BindingConflict, BindingInfo, BindingLayer,
    BindingSource,
};
use tracing::{info, warn};

pub type KeyMap = tui_pages::KeyMap<ResolvedAction>;
pub type InputRegistry = tui_pages::InputRegistry<ResolvedAction>;

pub fn build_pipeline(config: &crate::config::binds::config::Config, timeout_ms: u64) -> tui_pages::InputPipeline<ResolvedAction> {
    tui_pages::InputPipeline::new(load_from_config(config), timeout_ms)
}

pub fn empty() -> InputRegistry {
    tui_pages::InputRegistry::empty()
}

pub fn load_from_config(config: &crate::config::binds::config::Config) -> InputRegistry {
        load_from_config_with_catalog(config).0
}

/// Build the runtime registry *and* a source-tagged [`BindingCatalog`] beside
/// it. The registry stays the lookup-fast structure the input pipeline uses;
/// the catalog records where each binding came from (built-in default vs the
/// user's config) so diagnostics can explain conflicts. See
/// [`log_binding_conflicts`].
pub fn load_from_config_with_catalog(
    config: &crate::config::binds::config::Config,
) -> (InputRegistry, BindingCatalog<ResolvedAction>) {
        info!("Loading input registry from config...");
        let mut reg = system_defaults_for_keybinding_mode(&config.editor.keybinding_mode);
        // Everything installed so far is a built-in default.
        let mut catalog = BindingCatalog::from_registry(&reg, BindingSource::Builtin);

        merge_mode(&mut reg, &mut catalog, "general", &config.keybindings.general, resolve_action, false);
        // The `nor`/`ins`/`sel` sections are split: canvas modal actions are
        // handled by the canvas engine (see `build_canvas_keybindings`) and are
        // *not* mirrored into the keymap, so they keep their full modal
        // semantics (counts/operators). Only non-canvas actions land here.
        merge_mode(&mut reg, &mut catalog, "nor", &config.keybindings.nor, resolve_canvas_mode_action, true);
        merge_mode(&mut reg, &mut catalog, "ins", &config.keybindings.ins, resolve_canvas_mode_action, true);
        merge_mode(&mut reg, &mut catalog, "sel", &config.keybindings.sel, resolve_canvas_mode_action, true);
        merge_mode(&mut reg, &mut catalog, "common", &config.keybindings.common, resolve_action, false);
        merge_mode(&mut reg, &mut catalog, "command", &config.keybindings.command, resolve_action, false);
        merge_mode(&mut reg, &mut catalog, "picker", &config.keybindings.picker, resolve_action, false);
        merge_mode(&mut reg, &mut catalog, "global", &config.keybindings.global, resolve_action, false);

        (reg, catalog)
    }

/// Merge one config `[keybindings.<mode>]` section into the registry, recording
/// every binding in the catalog as [`BindingSource::Config`].
///
/// When `canvas_layer` is set (the `nor`/`ins`/`sel` sections), names that
/// resolve to a canvas modal action are skipped silently — they are owned by
/// the canvas engine, not the keymap.
fn merge_mode(
    registry: &mut InputRegistry,
    catalog: &mut BindingCatalog<ResolvedAction>,
    name: &str,
    map: &HashMap<String, Vec<String>>,
    resolver: fn(&str) -> Option<ResolvedAction>,
    canvas_layer: bool,
) {
        let count_before = registry.map_mut(name).bindings.len();
        for (action, seqs) in map {
            // Canvas modal actions are owned by the canvas engine, not the
            // keymap — skip them here so they keep counts/operators. Canvas
            // actions with no modal equivalent (e.g. exit_suggestions) fall
            // through to the keymap resolver below.
            if canvas_layer && config_name_to_canvas_key_action(action).is_some() {
                continue;
            }
            for seq_str in seqs {
                match resolver(action) {
                    Some(resolved) => {
                        add_config_binding(registry, catalog, name, action, seq_str, resolved)
                    }
                    None => warn!("Unknown action '{}'", action),
                }
            }
        }
        let after = registry.map_mut(name).bindings.len();
        info!(
            "Mode '{}' initialized: {} bindings ({} from config)",
            name,
            after,
            after - count_before
        );
}

/// Install a single config-sourced binding into both the runtime registry and
/// the provenance catalog. Empty/unparsable sequences are skipped.
fn add_config_binding(
    registry: &mut InputRegistry,
    catalog: &mut BindingCatalog<ResolvedAction>,
    mode: &str,
    action_name: &str,
    sequence: &str,
    action: ResolvedAction,
) {
        let seq: Vec<KeyChord> = parse_binding(sequence);
        if seq.is_empty() {
            warn!("Empty/unparsable binding '{}' for action '{}'", sequence, action_name);
            return;
        }
        catalog.push(BindingInfo {
            layer: BindingLayer::Keymap,
            mode: mode.to_string(),
            sequence: seq.clone(),
            action: action.clone(),
            source: BindingSource::Config,
        });
        registry.map_mut(mode).bindings.insert(seq, action);
}

/// Representative simultaneously-active mode stacks, in priority order. Used to
/// surface active-mode shadowing at startup. Mirrors the runtime's
/// `modes_for_app_mode` plus the client's overlay modes.
const ACTIVE_MODE_STACKS: &[&[&str]] = &[
    &["general", "global"],
    &["nor", "common", "global"],
    &["ins", "common", "global"],
    &["sel", "common", "global"],
    &["command"],
    &["picker", "global"],
];

/// Build the binding catalog and log every detected conflict as a warning. Run
/// once at startup so misconfigured keybindings are visible without a panel.
pub fn log_binding_conflicts(config: &crate::config::binds::config::Config) {
        let (_, catalog) = load_from_config_with_catalog(config);
        let mut reported = 0usize;

        // Same-mode duplicates are independent of which modes are active, so
        // report them once with an empty active stack (which yields no shadows).
        let no_modes: &[&str] = &[];
        for conflict in &analyze_keymap_bindings(&catalog, no_modes).conflicts {
            warn!(?conflict, "keybinding conflict");
            reported += 1;
        }

        // Active-mode shadowing depends on the active stack, so check each
        // realistic stack and report only the shadowing conflicts.
        for stack in ACTIVE_MODE_STACKS {
            for conflict in &analyze_keymap_bindings(&catalog, stack).conflicts {
                if matches!(conflict, BindingConflict::ActiveModeShadow { .. }) {
                    warn!(?stack, ?conflict, "keybinding conflict");
                    reported += 1;
                }
            }
        }

        if reported == 0 {
            info!("No keybinding conflicts detected");
        }
}

    /// Built‑in universal bindings that always work even without a config.
pub fn system_defaults() -> InputRegistry {
        system_defaults_for_keybinding_mode(&EditorKeybindingMode::default())
    }

pub fn system_defaults_for_keybinding_mode(_mode: &EditorKeybindingMode) -> InputRegistry {
        let mut reg = empty();

        // --- General Navigation Defaults ---
        let mut general = KeyMap::new("general");
        let mut add_gen = |code: KeyCode, act: &str| {
            if let Some(resolved) = resolve_action(act) {
                general
                    .bindings
                    .insert(vec![KeyChord::new(code, KeyModifiers::empty())], resolved);
            } else {
                warn!("Could not resolve default action: {}", act);
            }
        };
        add_gen(KeyCode::Up, "nav_up");
        add_gen(KeyCode::Down, "nav_down");
        add_gen(KeyCode::Left, "nav_left");
        add_gen(KeyCode::Right, "nav_right");
        add_gen(KeyCode::Enter, "nav_select");
        add_gen(KeyCode::Esc, "nav_esc");
        add_gen(KeyCode::Tab, "nav_next");
        add_gen(KeyCode::BackTab, "nav_prev");
        reg.maps.insert("general".to_string(), general);

        // --- Common / Global Defaults ---
        let mut common = KeyMap::new("common");
        if let Some(resolved) = resolve_action("force_quit") {
            common.bindings.insert(
                vec![KeyChord::new(KeyCode::Char('c'), KeyModifiers::CONTROL)],
                resolved,
            );
        }
        if let Some(resolved) = resolve_action("nav_esc") {
            common.bindings.insert(
                vec![KeyChord::new(KeyCode::Esc, KeyModifiers::empty())],
                resolved,
            );
        }
        reg.maps.insert("common".to_string(), common);

        // --- Command Mode Defaults ---
        let mut command = KeyMap::new("command");
        if let Some(e) = resolve_action("command_execute") {
            command.bindings.insert(
                vec![KeyChord::new(KeyCode::Enter, KeyModifiers::empty())],
                e,
            );
        }
        if let Some(e) = resolve_action("exit_command_mode") {
            command
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Esc, KeyModifiers::empty())], e);
        }
        if let Some(e) = resolve_action("command_backspace") {
            command.bindings.insert(
                vec![KeyChord::new(KeyCode::Backspace, KeyModifiers::empty())],
                e,
            );
        }
        reg.maps.insert("command".to_string(), command);

        // --- Palette Overlay Defaults ---
        let mut palette = KeyMap::new("palette");
        if let Some(e) = resolve_action("command_autocomplete") {
            palette
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Tab, KeyModifiers::empty())], e);
        }
        if let Some(e) = resolve_action("nav_up") {
            palette
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Up, KeyModifiers::empty())], e);
        }
        if let Some(e) = resolve_action("nav_down") {
            palette
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Down, KeyModifiers::empty())], e);
        }
        reg.maps.insert("palette".to_string(), palette);

        let mut picker = KeyMap::new("picker");
        if let Some(e) = resolve_action("nav_up") {
            picker
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Up, KeyModifiers::empty())], e);
        }
        if let Some(e) = resolve_action("nav_down") {
            picker
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Down, KeyModifiers::empty())], e);
        }
        if let Some(e) = resolve_action("nav_select") {
            picker.bindings.insert(
                vec![KeyChord::new(KeyCode::Enter, KeyModifiers::empty())],
                e,
            );
        }
        if let Some(e) = resolve_action("nav_esc") {
            picker
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Esc, KeyModifiers::empty())], e);
        }
        if let Some(e) = resolve_action("command_autocomplete") {
            picker
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Tab, KeyModifiers::empty())], e);
        }
        reg.maps.insert("picker".to_string(), picker);

        // The canvas widgets own their modal editing through their own
        // keybinding engine (`dispatch_canvas_key_hook`), and tui-pages routes
        // command-context keys to the keymap FIRST. So the built-in canvas
        // editing commands are deliberately NOT mirrored into the global
        // nor/ins/sel maps: mirroring them would let the keymap match `p`/`d`/`$`
        // itself — statelessly, losing counts/operators/find-char — and shadow
        // leader sequences whose second stroke is also a canvas command
        // (`space p`). These maps still hold whatever the user binds in the
        // `[keybindings.nor]`/`ins`/`sel` config sections (merged above via
        // `resolve_canvas_mode_action`), which the keymap claims at app level.
        reg.maps
            .entry("nor".to_string())
            .or_insert_with(|| KeyMap::new("nor"));
        reg.maps
            .entry("ins".to_string())
            .or_insert_with(|| KeyMap::new("ins"));
        reg.maps
            .entry("sel".to_string())
            .or_insert_with(|| KeyMap::new("sel"));

        reg
    }

fn resolve_canvas_mode_action(name: &str) -> Option<ResolvedAction> {
        resolve_canvas_action(name).or_else(|| resolve_action(name))
}

/// Map a config action name to a canvas *modal-engine* action, or `None` if the
/// name isn't owned by the canvas engine. Only these are routed to the engine
/// (and excluded from the keymap) by [`build_canvas_keybindings`] /
/// [`merge_mode`]. Names without a modal equivalent (e.g. `exit_suggestions`)
/// return `None` and remain keymap bindings.
pub fn config_name_to_canvas_key_action(name: &str) -> Option<CanvasKeyAction> {
        match CanvasKeyAction::from_name(name) {
            CanvasKeyAction::Unknown(_) => match name {
                // Client-side aliases the canvas preset parser doesn't know.
                "trigger_suggestions" => Some(CanvasKeyAction::OpenSuggestions),
                "select_suggestion" => Some(CanvasKeyAction::ApplySuggestion),
                _ => None,
            },
            // `exit`/`enter_decider` are dispatched specially in the keymap, not
            // by the modal engine.
            CanvasKeyAction::Exit | CanvasKeyAction::EnterDecider => None,
            action => Some(action),
        }
}

/// Build the canvas modal keybindings: the configured preset's defaults plus the
/// canvas-action overrides from `[keybindings.nor/ins/sel]`. Each override
/// *replaces* that action's default keys (an empty list disables it). Overrides
/// that conflict with another default are logged and skipped. The result is
/// installed on canvas widgets via `set_keybindings`.
pub fn build_canvas_keybindings(config: &crate::config::binds::config::Config) -> CanvasKeyBindings {
        let preset = config.editor.keybinding_mode.canvas_preset();
        let mut profile = CanvasKeybindingProfile::new(preset);
        for (mode, map) in [
            (AppMode::Nor, &config.keybindings.nor),
            (AppMode::Ins, &config.keybindings.ins),
            (AppMode::Sel, &config.keybindings.sel),
        ] {
            for (name, keys) in map {
                let Some(action) = config_name_to_canvas_key_action(name) else {
                    continue;
                };
                if let Err(err) = profile.remap_action(mode, action, keys.clone()) {
                    warn!(
                        "Canvas keybinding override for '{}' in {:?} rejected: {:?}",
                        name, mode, err
                    );
                }
            }
        }
        profile.current().clone()
}

fn resolve_canvas_action(name: &str) -> Option<ResolvedAction> {
        // Accept the CanvasAction-native suggestion names (as recommended for
        // `[keybindings.ins]`/`[keybindings.sel]`) alongside the CanvasKeyAction
        // names. These map straight onto the canvas suggestion actions.
        match name {
            "trigger_suggestions" => {
                return Some(ResolvedAction::Canvas(CanvasAction::TriggerSuggestions))
            }
            "select_suggestion" => {
                return Some(ResolvedAction::Canvas(CanvasAction::SelectSuggestion))
            }
            "exit_suggestions" => {
                return Some(ResolvedAction::Canvas(CanvasAction::ExitSuggestions))
            }
            _ => {}
        }

        let action = CanvasKeyAction::from_name(name);
        match action {
            CanvasKeyAction::Unknown(_) => None,
            CanvasKeyAction::Exit => Some(ResolvedAction::Canvas(CanvasAction::ExitEditMode)),
            CanvasKeyAction::EnterDecider => {
                Some(ResolvedAction::Canvas(CanvasAction::SelectSuggestion))
            }
            other => other.to_canvas_action().map(ResolvedAction::Canvas),
        }
}

fn resolve_action(name: &str) -> Option<ResolvedAction> {
        match name {
            "nav_up" => {
                return Some(ResolvedAction::Keybind(KeybindAction::Navigation(
                    KeybindDefaults::Up,
                )))
            }
            "nav_down" => {
                return Some(ResolvedAction::Keybind(KeybindAction::Navigation(
                    KeybindDefaults::Down,
                )))
            }
            "nav_left" => {
                return Some(ResolvedAction::Keybind(KeybindAction::Navigation(
                    KeybindDefaults::Left,
                )))
            }
            "nav_right" => {
                return Some(ResolvedAction::Keybind(KeybindAction::Navigation(
                    KeybindDefaults::Right,
                )))
            }
            "nav_select" => {
                return Some(ResolvedAction::Keybind(KeybindAction::Navigation(
                    KeybindDefaults::Select,
                )))
            }
            "nav_next" => {
                return Some(ResolvedAction::Keybind(KeybindAction::Navigation(
                    KeybindDefaults::Next,
                )))
            }
            "nav_prev" => {
                return Some(ResolvedAction::Keybind(KeybindAction::Navigation(
                    KeybindDefaults::Prev,
                )))
            }
            "nav_esc" => {
                return Some(ResolvedAction::Keybind(KeybindAction::Navigation(
                    KeybindDefaults::Escape,
                )))
            }
            _ => {}
        }

        let kb = match name {
            "toggle_sidebar" => Some(KeybindAction::ToggleSidebar),
            "toggle_buffer_list" => Some(KeybindAction::ToggleBufferList),
            "save" => Some(KeybindAction::Save),
            "force_quit" | "quit" | "exit" => Some(KeybindAction::ForceQuit),
            "save_and_quit" => Some(KeybindAction::SaveAndQuit),
            "revert" => Some(KeybindAction::Revert),
            "previous_entry" => Some(KeybindAction::PreviousEntry),
            "next_entry" => Some(KeybindAction::NextEntry),
            "find_file_palette_toggle" => Some(KeybindAction::CommandLine(
                KeybindActionCommand::FindFilePaletteToggle,
            )),
            "picker_toggle" => Some(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggle,
            )),
            "picker_toggle_current" => Some(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggleCurrent,
            )),

            "next_buffer" => Some(KeybindAction::Buffer(KeybindActionBuffer::NextBuffer)),
            "previous_buffer" => Some(KeybindAction::Buffer(KeybindActionBuffer::PreviousBuffer)),
            "close_buffer" => Some(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)),
            "split_vertical" => Some(KeybindAction::Pane(KeybindActionPane::SplitVertical)),
            "split_horizontal" => Some(KeybindAction::Pane(KeybindActionPane::SplitHorizontal)),
            "close_pane" => Some(KeybindAction::Pane(KeybindActionPane::ClosePane)),
            "focus_next_pane" => Some(KeybindAction::Pane(KeybindActionPane::FocusNextPane)),
            "focus_prev_pane" => Some(KeybindAction::Pane(KeybindActionPane::FocusPrevPane)),

            "enter_command_mode" => Some(KeybindAction::CommandLine(
                KeybindActionCommand::EnterCommandMode,
            )),
            "exit_command_mode" => Some(KeybindAction::CommandLine(
                KeybindActionCommand::ExitCommandMode,
            )),
            "command_execute" => Some(KeybindAction::CommandLine(
                KeybindActionCommand::CommandExecute,
            )),
            "command_backspace" => Some(KeybindAction::CommandLine(
                KeybindActionCommand::CommandBackspace,
            )),
            "command_autocomplete" => Some(KeybindAction::CommandLine(
                KeybindActionCommand::CommandAutocomplete,
            )),
            _ => None,
        };

        kb.map(ResolvedAction::Keybind)
}
