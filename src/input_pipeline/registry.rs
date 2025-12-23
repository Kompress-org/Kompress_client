// src/input_pipeline/registry.rs
use std::collections::HashMap;
use std::collections::HashSet;
use crate::input_pipeline::key_chord::KeyChord;
use crate::input_pipeline::response::InputHint;
use crate::config::binds::key_sequences::{parse_binding, ParsedKey};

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
                            .map(|pk| KeyChord {
                                code: pk.code,
                                modifiers: pk.modifiers,
                            })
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
}
