// src/input_pipeline/registry.rs
use crate::action_engine::canvas_action::KeybindAction;
use crate::action_engine::canvas_action::KeybindActionBuffer;
use crate::action_engine::canvas_action::KeybindActionCommand;
use crate::action_engine::canvas_action::KeybindActionPane;
use crate::action_engine::canvas_action::KeybindDefaults;
use crate::action_engine::canvas_action::ResolvedAction;
use crate::config::binds::key_sequences::{parse_binding, ParsedKey};
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::response::InputHint;
use canvas::CanvasAction;
use crossterm::event::KeyCode;
use crossterm::event::KeyModifiers;
use std::collections::HashMap;
use std::collections::HashSet;
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct KeyMap {
    pub id: String,
    pub bindings: HashMap<Vec<KeyChord>, ResolvedAction>,
}

impl KeyMap {
    pub fn new<S: Into<String>>(id: S) -> Self {
        Self {
            id: id.into(),
            bindings: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct InputRegistry {
    pub maps: HashMap<String, KeyMap>,
}

impl InputRegistry {
    pub fn empty() -> Self {
        Self {
            maps: HashMap::new(),
        }
    }

    pub fn load_from_config(config: &crate::config::binds::config::Config) -> Self {
        info!("Loading input registry from config...");
        let mut reg = InputRegistry::system_defaults();

        macro_rules! merge_mode {
            ($name:literal, $map:expr) => {{
                let keymap = reg
                    .maps
                    .entry($name.to_string())
                    .or_insert_with(|| KeyMap::new($name));
                let count_before = keymap.bindings.len();

                for (action, seqs) in $map {
                    for seq_str in seqs {
                        let parsed: Vec<ParsedKey> = parse_binding(seq_str);
                        if parsed.is_empty() {
                            continue;
                        }

                        let seq: Vec<KeyChord> = parsed
                            .iter()
                            .map(|pk| KeyChord {
                                code: pk.code,
                                modifiers: pk.modifiers,
                            })
                            .collect();

                        if let Some(resolved) = Self::resolve_action(action) {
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

        merge_mode!("general", &config.keybindings.general);
        merge_mode!("common", &config.keybindings.common);
        merge_mode!("nor", &config.keybindings.nor);
        merge_mode!("ins", &config.keybindings.ins);
        merge_mode!("sel", &config.keybindings.sel);
        merge_mode!("command", &config.keybindings.command);
        merge_mode!("picker", &config.keybindings.picker);
        merge_mode!("global", &config.keybindings.global);

        reg
    }

    pub fn match_action(&self, seq: &[KeyChord], modes: &[&str]) -> Option<ResolvedAction> {
        for mode in modes {
            if let Some(map) = self.maps.get(*mode) {
                if let Some(action) = map.bindings.get(seq) {
                    return Some(action.clone());
                }
            }
        }
        None
    }

    pub fn get_hints(&self, prefix: &[KeyChord], modes: &[&str]) -> Vec<InputHint> {
        let mut hints = Vec::new();
        let mut seen_keys = HashSet::new();

        for mode in modes {
            if let Some(map) = self.maps.get(*mode) {
                for (seq, action) in &map.bindings {
                    if seq.len() > prefix.len() && seq.starts_with(prefix) {
                        let next_chord = seq[prefix.len()];
                        if seen_keys.insert(next_chord) {
                            hints.push(InputHint {
                                key: next_chord,
                                action: action.clone(),
                            });
                        }
                    }
                }
            }
        }
        hints
    }

    pub fn starts_sequence(&self, chord: &KeyChord, modes: &[&str]) -> bool {
        let seq = [*chord];
        for mode in modes {
            if let Some(map) = self.maps.get(*mode) {
                for key_seq in map.bindings.keys() {
                    if key_seq.starts_with(&seq) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn is_prefix(&self, seq: &[KeyChord], modes: &[&str]) -> bool {
        if seq.is_empty() {
            return false;
        }
        for mode in modes {
            if let Some(map) = self.maps.get(*mode) {
                for key_seq in map.bindings.keys() {
                    if key_seq.len() > seq.len()
                        && key_seq.iter().zip(seq.iter()).all(|(a, b)| a == b)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn total_bindings(&self) -> usize {
        self.maps.values().map(|m| m.bindings.len()).sum()
    }

    /// Built‑in universal bindings that always work even without a config.
    pub fn system_defaults() -> Self {
        let mut reg = InputRegistry::empty();

        // --- General Navigation Defaults ---
        let mut general = KeyMap::new("general");
        let mut add_gen = |code: KeyCode, act: &str| {
            if let Some(resolved) = Self::resolve_action(act) {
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
        if let Some(resolved) = Self::resolve_action("force_quit") {
            common.bindings.insert(
                vec![KeyChord::new(KeyCode::Char('c'), KeyModifiers::CONTROL)],
                resolved,
            );
        }
        reg.maps.insert("common".to_string(), common);

        // --- Command Mode Defaults ---
        let mut command = KeyMap::new("command");
        if let Some(e) = Self::resolve_action("command_execute") {
            command.bindings.insert(
                vec![KeyChord::new(KeyCode::Enter, KeyModifiers::empty())],
                e,
            );
        }
        if let Some(e) = Self::resolve_action("exit_command_mode") {
            command
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Esc, KeyModifiers::empty())], e);
        }
        if let Some(e) = Self::resolve_action("command_backspace") {
            command.bindings.insert(
                vec![KeyChord::new(KeyCode::Backspace, KeyModifiers::empty())],
                e,
            );
        }
        reg.maps.insert("command".to_string(), command);

        // --- Palette Overlay Defaults ---
        let mut palette = KeyMap::new("palette");
        if let Some(e) = Self::resolve_action("command_autocomplete") {
            palette
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Tab, KeyModifiers::empty())], e);
        }
        if let Some(e) = Self::resolve_action("nav_up") {
            palette
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Up, KeyModifiers::empty())], e);
        }
        if let Some(e) = Self::resolve_action("nav_down") {
            palette
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Down, KeyModifiers::empty())], e);
        }
        reg.maps.insert("palette".to_string(), palette);

        let mut picker = KeyMap::new("picker");
        if let Some(e) = Self::resolve_action("nav_up") {
            picker
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Up, KeyModifiers::empty())], e);
        }
        if let Some(e) = Self::resolve_action("nav_down") {
            picker
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Down, KeyModifiers::empty())], e);
        }
        if let Some(e) = Self::resolve_action("nav_select") {
            picker.bindings.insert(
                vec![KeyChord::new(KeyCode::Enter, KeyModifiers::empty())],
                e,
            );
        }
        if let Some(e) = Self::resolve_action("nav_esc") {
            picker
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Esc, KeyModifiers::empty())], e);
        }
        if let Some(e) = Self::resolve_action("command_autocomplete") {
            picker
                .bindings
                .insert(vec![KeyChord::new(KeyCode::Tab, KeyModifiers::empty())], e);
        }
        reg.maps.insert("picker".to_string(), picker);

        reg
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

        // --- Canvas (editor) actions ---
        let ca = match name {
            "move_up" | "previous_line" => Some(CanvasAction::MoveUp),
            "move_down" | "next_line" => Some(CanvasAction::MoveDown),
            "move_left" => Some(CanvasAction::MoveLeft),
            "move_right" => Some(CanvasAction::MoveRight),
            "move_line_start" => Some(CanvasAction::MoveLineStart),
            "move_line_end" => Some(CanvasAction::MoveLineEnd),
            "move_word_next" => Some(CanvasAction::MoveWordNext),
            "move_word_prev" => Some(CanvasAction::MoveWordPrev),
            "move_word_end" => Some(CanvasAction::MoveWordEnd),
            "move_word_end_prev" => Some(CanvasAction::MoveWordEndPrev),
            "move_first_line" => Some(CanvasAction::MoveFirstLine),
            "move_last_line" => Some(CanvasAction::MoveLastLine),

            "delete_char_forward" | "delete_forward" => Some(CanvasAction::DeleteForward),
            "delete_char_backward" | "backspace" => Some(CanvasAction::DeleteBackward),
            "enter_edit_mode_before" => Some(CanvasAction::EnterEditMode),
            "enter_edit_mode_after" => Some(CanvasAction::EnterEditModeAfter),
            "exit_edit_mode" | "exit" | "nav_esc" => Some(CanvasAction::ExitEditMode),

            "enter_highlight_mode" => Some(CanvasAction::EnterHighlightMode),
            "enter_highlight_mode_linewise" => Some(CanvasAction::EnterHighlightModeLinewise),
            "exit_highlight_mode" => Some(CanvasAction::ExitHighlightMode),

            "next_field" | "nav_next" | "nav_select" | "enter_decider" => {
                Some(CanvasAction::NextField)
            }
            "prev_field" | "nav_prev" => Some(CanvasAction::PrevField),

            // Use variants already existing in CanvasAction
            "suggestion_up" => Some(CanvasAction::SuggestionUp),
            "suggestion_down" => Some(CanvasAction::SuggestionDown),
            _ => None,
        };

        if let Some(ca) = ca {
            return Some(ResolvedAction::Canvas(ca));
        }

        // TOTO je len na input_pipeline parsing z configu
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
}
