// src/input_pipeline/registry.rs
use std::collections::HashMap;
use std::collections::HashSet;
use crossterm::event::KeyCode;
use crossterm::event::KeyModifiers;
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::response::InputHint;
use crate::config::binds::key_sequences::{parse_binding, ParsedKey};
use tracing::{info, debug, warn};

#[derive(Debug, Clone)]
pub struct KeyMap {
    pub id: String,
    pub bindings: HashMap<Vec<KeyChord>, String>,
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
                let keymap = reg.maps.entry($name.to_string()).or_insert_with(|| KeyMap::new($name));
                let count_before = keymap.bindings.len();

                for (action, seqs) in $map {
                    for seq_str in seqs {
                        let parsed: Vec<ParsedKey> = parse_binding(seq_str);
                        if parsed.is_empty() { 
                            warn!("Failed to parse binding '{}' for action '{}'", seq_str, action);
                            continue; 
                        }

                        let seq: Vec<KeyChord> = parsed.iter()
                            .map(|pk| KeyChord { code: pk.code, modifiers: pk.modifiers })
                            .collect();

                        keymap.bindings.insert(seq, action.clone());
                    }
                }
                info!("Mode '{}' initialized: {} bindings ({} from config)", $name, keymap.bindings.len(), keymap.bindings.len() - count_before);
            }};
        }

        merge_mode!("general", &config.keybindings.general);
        merge_mode!("common", &config.keybindings.common);
        merge_mode!("read_only", &config.keybindings.read_only);
        merge_mode!("edit", &config.keybindings.edit);
        merge_mode!("highlight", &config.keybindings.highlight);
        merge_mode!("command", &config.keybindings.command);
        merge_mode!("global", &config.keybindings.global);
        
        reg
    }

    pub fn match_action(&self, seq: &[KeyChord], modes: &[&str]) -> Option<String> {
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
                                action_id: action.clone(),
                                description: action.replace('_', " "),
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

    /// The "Universal Truths" that work out of the box.
    pub fn system_defaults() -> Self {
        let mut reg = InputRegistry::empty();

        // General Navigation Defaults
        let mut general = KeyMap::new("general");
        let mut add_gen = |code: KeyCode, act: &str| {
            general.bindings.insert(vec![KeyChord::new(code, KeyModifiers::empty())], act.to_string());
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

        // Common / Global Defaults
        let mut common = KeyMap::new("common");
        // Ctrl+C is the universal panic button
        common.bindings.insert(
            vec![KeyChord::new(KeyCode::Char('c'), KeyModifiers::CONTROL)],
            "force_quit".to_string()
        );
        reg.maps.insert("common".to_string(), common);

        // Command Mode Defaults
        let mut command = KeyMap::new("command");
        command.bindings.insert(vec![KeyChord::new(KeyCode::Enter, KeyModifiers::empty())], "command_execute".to_string());
        command.bindings.insert(vec![KeyChord::new(KeyCode::Esc, KeyModifiers::empty())], "exit_command_mode".to_string());
        command.bindings.insert(vec![KeyChord::new(KeyCode::Backspace, KeyModifiers::empty())], "command_backspace".to_string());
        reg.maps.insert("command".to_string(), command);

        reg
    }
}
