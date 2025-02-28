// client/src/config.rs

use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use crossterm::event::{KeyCode, KeyModifiers};

#[derive(Debug, Deserialize, Default)]
pub struct ColorsConfig {
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_theme() -> String {
    "light".to_string()
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub keybindings: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub colors: ColorsConfig,
}

impl Config {
    /// Loads the configuration from "config.toml" in the client crate directory.
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        // env!("CARGO_MANIFEST_DIR") resolves to the directory where the Cargo.toml of
        // the client crate is located.
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let config_path = Path::new(manifest_dir).join("config.toml");
        let config_str = std::fs::read_to_string(&config_path)
            .map_err(|e| format!("Failed to read config file at {:?}: {}", config_path, e))?;
        let config: Config = toml::from_str(&config_str)?;
        Ok(config)
    }

    pub fn get_action_for_key(
        &self,
        key: KeyCode,
        modifiers: KeyModifiers,
    ) -> Option<&str> {
        for (action, bindings) in &self.keybindings {
            // Skip mode toggle actions
            if action == "enter_edit_mode" || action == "exit_edit_mode" {
                continue;
            }
            for binding in bindings {
                if Self::matches_keybinding(binding, key, modifiers) {
                    return Some(action);
                }
            }
        }
        None
    }

    /// Checks if a sequence of keys matches any keybinding
    pub fn matches_key_sequence(&self, sequence: &[KeyCode]) -> Option<&str> {
        if sequence.is_empty() {
            return None;
        }
        
        // Convert key sequence to a string (for simple character sequences)
        let sequence_str: String = sequence.iter().filter_map(|key| {
            if let KeyCode::Char(c) = key {
                Some(*c)
            } else {
                None
            }
        }).collect();
        
        if sequence_str.is_empty() {
            return None;
        }
        
        // Check if this sequence matches any binding
        for (action, bindings) in &self.keybindings {
            for binding in bindings {
                // Skip bindings with modifiers (those contain '+')
                if binding.contains('+') {
                    continue;
                }
                
                if binding == &sequence_str {
                    return Some(action);
                }
            }
        }
        
        None
    }

    fn matches_keybinding(
        binding: &str,
        key: KeyCode,
        modifiers: KeyModifiers,
    ) -> bool {
        // For multi-character bindings without modifiers, we handle them in matches_key_sequence
        if binding.len() > 1 && !binding.contains('+') {
        return match binding.to_lowercase().as_str() {
            "left" => key == KeyCode::Left,
            "right" => key == KeyCode::Right,
            "up" => key == KeyCode::Up,
            "down" => key == KeyCode::Down,
            "esc" => key == KeyCode::Esc,
            "enter" => key == KeyCode::Enter,
            _ => false,
        };
        }
        
        let parts: Vec<&str> = binding.split('+').collect();
        let mut expected_modifiers = KeyModifiers::empty();
        let mut expected_key = None;

        for part in parts {
            match part.to_lowercase().as_str() {
                "ctrl" => expected_modifiers |= KeyModifiers::CONTROL,
                "shift" => expected_modifiers |= KeyModifiers::SHIFT,
                "alt" => expected_modifiers |= KeyModifiers::ALT,
                "left" => expected_key = Some(KeyCode::Left),
                "right" => expected_key = Some(KeyCode::Right),
                "up" => expected_key = Some(KeyCode::Up),
                "down" => expected_key = Some(KeyCode::Down),
                "esc" => expected_key = Some(KeyCode::Esc),
                "enter" => expected_key = Some(KeyCode::Enter),
                ":" => expected_key = Some(KeyCode::Char(':')),
                part => {
                    if part.len() == 1 {
                        let c = part.chars().next().unwrap();
                        expected_key = Some(KeyCode::Char(c));
                    }
                }
            }
        }

        modifiers == expected_modifiers && Some(key) == expected_key
    }

    pub fn get_action_for_command(&self, command: &str) -> Option<&str> {
        for (action, bindings) in &self.keybindings {
            for binding in bindings {
                if binding.starts_with(':') && binding.trim_start_matches(':') == command {
                    return Some(action);
                }
            }
        }
        None
    }

    pub fn is_enter_edit_mode_before(&self, key: KeyCode, modifiers: KeyModifiers) -> bool {
        if let Some(bindings) = self.keybindings.get("enter_edit_mode_before") {
            bindings.iter().any(|b| Self::matches_keybinding(b, key, modifiers))
        } else {
            false
        }
    }

    pub fn is_enter_edit_mode_after(&self, key: KeyCode, modifiers: KeyModifiers) -> bool {
        if let Some(bindings) = self.keybindings.get("enter_edit_mode_after") {
            bindings.iter().any(|b| Self::matches_keybinding(b, key, modifiers))
        } else {
            false
        }
    }

    pub fn is_enter_edit_mode(&self, key: KeyCode, modifiers: KeyModifiers) -> bool {
        self.is_enter_edit_mode_before(key, modifiers) ||
        self.is_enter_edit_mode_after(key, modifiers)
    }

    pub fn is_exit_edit_mode(&self, key: KeyCode, modifiers: KeyModifiers) -> bool {
        if let Some(bindings) = self.keybindings.get("exit_edit_mode") {
            bindings.iter().any(|b| Self::matches_keybinding(b, key, modifiers))
        } else {
            false
        }
    }

    pub fn is_enter_command_mode(&self, key: KeyCode, modifiers: KeyModifiers) -> bool {
        if let Some(bindings) = self.keybindings.get("enter_command_mode") {
            bindings.iter().any(|b| Self::matches_keybinding(b, key, modifiers))
        } else {
            false
        }
    }

    pub fn is_exit_command_mode(&self, key: KeyCode, modifiers: KeyModifiers) -> bool {
        if let Some(bindings) = self.keybindings.get("exit_command_mode") {
            bindings.iter().any(|b| Self::matches_keybinding(b, key, modifiers))
        } else {
            false
        }
    }

    pub fn has_key_for_action(&self, action: &str, key_char: char) -> bool {
        if let Some(bindings) = self.keybindings.get(action) {
            for binding in bindings {
                if binding == &key_char.to_string() {
                    return true;
                }
            }
        }
        false
    }

    // This method handles all keybinding formats, both with and without +
    pub fn matches_key_sequence_generalized(&self, sequence: &[KeyCode]) -> Option<&str> {
        if sequence.is_empty() {
            return None;
        }

        // Get string representations of the sequence
        let sequence_str = sequence.iter()
            .map(|k| crate::config::key_sequences::key_to_string(k))
            .collect::<Vec<String>>()
            .join("");

        // Add the missing sequence_plus definition
        let sequence_plus = sequence.iter()
            .map(|k| crate::config::key_sequences::key_to_string(k))
            .collect::<Vec<String>>()
            .join("+");

        // Check for matches in all binding formats
        for (action, bindings) in &self.keybindings {
            for binding in bindings {
                let normalized_binding = binding.to_lowercase();

                // Check if binding matches any of our formats
                if normalized_binding == sequence_str || normalized_binding == sequence_plus {
                    return Some(action);
                }

                // Special case for + format in bindings
                if binding.contains('+') {
                    let normalized_sequence = sequence.iter()
                        .map(|k| crate::config::key_sequences::key_to_string(k))
                        .collect::<Vec<String>>();

                    let binding_parts: Vec<&str> = binding.split('+').collect();

                    if binding_parts.len() == sequence.len() {
                        let matches = binding_parts.iter().enumerate().all(|(i, part)| {
                            part.to_lowercase() == normalized_sequence[i].to_lowercase()
                        });

                        if matches {
                            return Some(action);
                        }
                    }
                }
            }
        }

        None
    }

    // Check if the current key sequence is a prefix of a longer binding
    pub fn is_key_sequence_prefix(&self, sequence: &[KeyCode]) -> bool {
        if sequence.is_empty() {
            return false;
        }

        // Get string representation of the sequence
        let sequence_str = sequence.iter()
            .map(|k| crate::config::key_sequences::key_to_string(k))
            .collect::<Vec<String>>()
            .join("");

        // Check all bindings to see if our sequence is a prefix
        for (_, bindings) in &self.keybindings {
            for binding in bindings {
                let normalized_binding = binding.to_lowercase();

                // Check standard format
                if normalized_binding.starts_with(&sequence_str) &&
                   normalized_binding.len() > sequence_str.len() {
                    return true;
                }

                // Check + format
                if binding.contains('+') {
                    let binding_parts: Vec<&str> = binding.split('+').collect();
                    let sequence_parts = sequence.iter()
                        .map(|k| crate::config::key_sequences::key_to_string(k))
                        .collect::<Vec<String>>();

                    if binding_parts.len() > sequence_parts.len() {
                        let prefix_matches = sequence_parts.iter().enumerate().all(|(i, part)| {
                            binding_parts.get(i).map_or(false, |b| b.to_lowercase() == part.to_lowercase())
                        });

                        if prefix_matches {
                            return true;
                        }
                    }
                }
            }
        }

        false
    }

    pub fn is_command_execute(&self, key: KeyCode, modifiers: KeyModifiers) -> bool {
        if let Some(bindings) = self.keybindings.get("command_execute") {
            bindings.iter().any(|b| Self::matches_keybinding(b, key, modifiers))
        } else {
            // Fall back to Enter key if no command_execute is defined
            key == KeyCode::Enter && modifiers.is_empty()
        }
    }

    pub fn is_command_backspace(&self, key: KeyCode, modifiers: KeyModifiers) -> bool {
        if let Some(bindings) = self.keybindings.get("command_backspace") {
            bindings.iter().any(|b| Self::matches_keybinding(b, key, modifiers))
        } else {
            // Fall back to Backspace key if no command_backspace is defined
            key == KeyCode::Backspace && modifiers.is_empty()
        }
    }
}
