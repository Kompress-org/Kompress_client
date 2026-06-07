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
use tui_pages::canvas::BuiltinCanvasKeybindingPreset;
use tui_pages::canvas::CanvasAction;
use tui_pages::canvas::CanvasKeyAction;
use tui_pages::KeyChord;
use tui_pages::parse_binding;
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
        info!("Loading input registry from config...");
        let mut reg = system_defaults_for_keybinding_mode(&config.editor.keybinding_mode);

        macro_rules! merge_mode {
            ($name:literal, $map:expr, $resolver:expr) => {{
                let keymap = reg
                    .maps
                    .entry($name.to_string())
                    .or_insert_with(|| KeyMap::new($name));
                let count_before = keymap.bindings.len();

                for (action, seqs) in $map {
                    for seq_str in seqs {
                        let seq: Vec<KeyChord> = parse_binding(seq_str);
                        if seq.is_empty() {
                            continue;
                        }

                        if let Some(resolved) = $resolver(action) {
                            keymap.bindings.insert(seq, resolved);
                        } else {
                            warn!("Unknown action '{}'", action);
                        }
                    }
                }
                info!(
                    "Mode '{}' initialized: {} bindings ({} from config)",
                    $name,
                    keymap.bindings.len(),
                    keymap.bindings.len() - count_before
                );
            }};
        }

        merge_mode!("general", &config.keybindings.general, resolve_action);
        merge_mode!("nor", &config.keybindings.nor, resolve_canvas_mode_action);
        merge_mode!("ins", &config.keybindings.ins, resolve_canvas_mode_action);
        merge_mode!("sel", &config.keybindings.sel, resolve_canvas_mode_action);
        merge_mode!("common", &config.keybindings.common, resolve_action);
        merge_mode!("command", &config.keybindings.command, resolve_action);
        merge_mode!("picker", &config.keybindings.picker, resolve_action);
        merge_mode!("global", &config.keybindings.global, resolve_action);

        reg
    }

    /// Built‑in universal bindings that always work even without a config.
pub fn system_defaults() -> InputRegistry {
        system_defaults_for_keybinding_mode(&EditorKeybindingMode::default())
    }

pub fn system_defaults_for_keybinding_mode(mode: &EditorKeybindingMode) -> InputRegistry {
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

        let mut normal = reg.maps.remove("nor").unwrap_or_else(|| KeyMap::new("nor"));
        let mut insert = reg.maps.remove("ins").unwrap_or_else(|| KeyMap::new("ins"));
        let mut select = reg.maps.remove("sel").unwrap_or_else(|| KeyMap::new("sel"));
        bind_canvas_preset_defaults(mode, &mut normal, &mut insert, &mut select);
        reg.maps.insert("nor".to_string(), normal);
        reg.maps.insert("ins".to_string(), insert);
        reg.maps.insert("sel".to_string(), select);

        reg
    }

fn bind_canvas_preset_defaults(
    mode: &EditorKeybindingMode,
    normal: &mut KeyMap,
    insert: &mut KeyMap,
    select: &mut KeyMap,
) {
        let preset = match mode {
            EditorKeybindingMode::Default | EditorKeybindingMode::Vim => {
                BuiltinCanvasKeybindingPreset::Vim
            }
            EditorKeybindingMode::Helix => BuiltinCanvasKeybindingPreset::Helix,
            EditorKeybindingMode::Emacs => BuiltinCanvasKeybindingPreset::Emacs,
            EditorKeybindingMode::Vscode => BuiltinCanvasKeybindingPreset::Vscode,
        };

        for binding in tui_pages::canvas::default_builtin_action_bindings(preset) {
            let sequence = binding
                .sequence
                .into_iter()
                .map(|stroke| KeyChord::new(stroke.code, stroke.modifiers))
                .collect::<Vec<_>>();
            let action = ResolvedAction::Canvas(binding.action);

            match binding.mode {
                tui_pages::canvas::AppMode::Nor => normal.bind(sequence, action),
                tui_pages::canvas::AppMode::Ins => insert.bind(sequence, action),
                tui_pages::canvas::AppMode::Sel => select.bind(sequence, action),
                _ => {}
            }
        }
}

fn resolve_canvas_mode_action(name: &str) -> Option<ResolvedAction> {
        resolve_canvas_action(name).or_else(|| resolve_action(name))
}

fn resolve_canvas_action(name: &str) -> Option<ResolvedAction> {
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
