// src/input_dsl/registry.rs
use std::collections::HashMap;
use crate::input_dsl::key_chord::KeyChord;
use crate::config::binds::key_sequences::{parse_binding, ParsedKey};

/// Represents one logical keybinding table (e.g. "edit", "read_only", etc.)
#[derive(Debug, Clone)]
pub struct KeyMap {
    pub id: String,
    pub bindings: HashMap<Vec<KeyChord>, String>, // key sequence → action
}

impl KeyMap {
    pub fn new<S: Into<String>>(id: S) -> Self {
        Self { id: id.into(), bindings: HashMap::new() }
    }
}

#[derive(Debug, Clone)]
pub struct InputRegistry {
    pub maps: HashMap<String, KeyMap>, // mode name → KeyMap
}

impl InputRegistry {
    pub fn empty() -> Self {
        Self { maps: HashMap::new() }
    }

    /// Build a registry from your current Config (config.toml)
    pub fn load_from_config(config: &crate::config::binds::config::Config) -> Self {
        let mut reg = InputRegistry::empty();

        macro_rules! add_mode {
            ($name:literal, $map:expr) => {{
                let mut keymap = KeyMap::new($name);
                for (action, seqs) in $map {
                    for seq_str in seqs {
                        let parsed: Vec<ParsedKey> = parse_binding(seq_str);
                        if parsed.is_empty() {
                            continue;
                        }
                        let seq: Vec<KeyChord> = parsed
                            .iter()
                            .map(|pk| KeyChord { code: pk.code, modifiers: pk.modifiers })
                            .collect();
                        keymap.bindings.insert(seq, action.clone());
                    }
                }
                reg.maps.insert($name.to_string(), keymap);
            }};
        }

        add_mode!("general", &config.keybindings.general);
        add_mode!("common", &config.keybindings.common);
        add_mode!("read_only", &config.keybindings.read_only);
        add_mode!("edit", &config.keybindings.edit);
        add_mode!("highlight", &config.keybindings.highlight);
        add_mode!("command", &config.keybindings.command);
        add_mode!("global", &config.keybindings.global);

        reg
    }

    /// Try to find an action for this key sequence in active modes (checked in order)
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

    /// Check if seq is a strict prefix of any binding in the active modes
    pub fn is_prefix(&self, seq: &[crate::input_dsl::key_chord::KeyChord], modes: &[&str]) -> bool {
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

    /// Optional convenience: count total bindings (for debug)
    pub fn total_bindings(&self) -> usize {
        self.maps.values().map(|m| m.bindings.len()).sum()
    }
}
