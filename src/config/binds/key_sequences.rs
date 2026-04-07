// client/src/config/key_sequences.rs
use crossterm::event::{KeyCode, KeyModifiers};
use std::time::{Duration, Instant};
use tracing::info;

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedKey {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

#[derive(Debug, Clone)]
pub struct KeySequenceTracker {
    pub current_sequence: Vec<KeyCode>,
    pub last_key_time: Instant,
    pub timeout: Duration,
}

impl KeySequenceTracker {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            current_sequence: Vec::new(),
            last_key_time: Instant::now(),
            timeout: Duration::from_millis(timeout_ms),
        }
    }

    pub fn reset(&mut self) {
        info!(
            "KeySequenceTracker.reset() from {:?}",
            self.current_sequence
        );
        self.current_sequence.clear();
        self.last_key_time = Instant::now();
    }

    pub fn add_key(&mut self, key: KeyCode) -> bool {
        let now = Instant::now();
        if now.duration_since(self.last_key_time) > self.timeout {
            info!("KeySequenceTracker timeout — reset before adding {:?}", key);
            self.reset();
        }

        self.current_sequence.push(key);
        self.last_key_time = now;
        info!(
            "KeySequenceTracker state after add: {:?}",
            self.current_sequence
        );
        true
    }

    pub fn get_sequence(&self) -> Vec<KeyCode> {
        self.current_sequence.clone()
    }

    // Convert a sequence of keys to a string representation
    pub fn sequence_to_string(&self) -> String {
        self.current_sequence
            .iter()
            .map(|k| key_to_string(k))
            .collect()
    }

    // Convert a sequence to a format with + between keys
    pub fn sequence_to_plus_format(&self) -> String {
        if self.current_sequence.is_empty() {
            return String::new();
        }

        let parts: Vec<String> = self
            .current_sequence
            .iter()
            .map(|k| key_to_string(k))
            .collect();

        parts.join("+")
    }
}

// Helper function to convert any KeyCode to a string representation
pub fn key_to_string(key: &KeyCode) -> String {
    match key {
        KeyCode::Char(' ') => "space".to_string(),
        KeyCode::Char(c) => c.to_string(),
        KeyCode::Left => "left".to_string(),
        KeyCode::Right => "right".to_string(),
        KeyCode::Up => "up".to_string(),
        KeyCode::Down => "down".to_string(),
        KeyCode::Esc => "esc".to_string(),
        KeyCode::Enter => "enter".to_string(),
        KeyCode::Backspace => "backspace".to_string(),
        KeyCode::Delete => "delete".to_string(),
        KeyCode::Tab => "tab".to_string(),
        KeyCode::BackTab => "backtab".to_string(),
        KeyCode::Home => "home".to_string(),
        KeyCode::End => "end".to_string(),
        KeyCode::PageUp => "pageup".to_string(),
        KeyCode::PageDown => "pagedown".to_string(),
        KeyCode::Insert => "insert".to_string(),
        _ => format!("{:?}", key).to_lowercase(),
    }
}

// Helper function to convert a string to a KeyCode
pub fn string_to_keycode(s: &str) -> Option<KeyCode> {
    match s.to_lowercase().as_str() {
        "space" => Some(KeyCode::Char(' ')),
        "left" => Some(KeyCode::Left),
        "right" => Some(KeyCode::Right),
        "up" => Some(KeyCode::Up),
        "down" => Some(KeyCode::Down),
        "esc" => Some(KeyCode::Esc),
        "enter" => Some(KeyCode::Enter),
        "backspace" => Some(KeyCode::Backspace),
        "delete" => Some(KeyCode::Delete),
        "tab" => Some(KeyCode::Tab),
        "backtab" => Some(KeyCode::BackTab),
        "home" => Some(KeyCode::Home),
        "end" => Some(KeyCode::End),
        "pageup" => Some(KeyCode::PageUp),
        "pagedown" => Some(KeyCode::PageDown),
        "insert" => Some(KeyCode::Insert),
        s if s.len() == 1 => s.chars().next().map(KeyCode::Char),
        _ => None,
    }
}

pub fn parse_binding(binding: &str) -> Vec<ParsedKey> {
    let mut sequence = Vec::new();

    // Helper to check if a string is a modifier name
    let is_modifier = |s: &str| {
        matches!(
            s.to_lowercase().as_str(),
            "ctrl" | "control" | "shift" | "alt" | "super" | "windows" | "cmd" | "hyper" | "meta"
        )
    };

    // Split by space first (explicit sequence separator)
    let space_parts: Vec<&str> = if binding.contains(' ') {
        binding.split(' ').collect()
    } else {
        vec![binding]
    };

    for space_part in space_parts {
        // For each space-separated part, check if it's a modifier combo or sequence
        if space_part.contains('+') {
            let plus_parts: Vec<&str> = space_part.split('+').collect();

            // Count how many parts (excluding the last) are modifiers
            let modifier_count = plus_parts
                .iter()
                .take(plus_parts.len().saturating_sub(1))
                .filter(|p| is_modifier(p))
                .count();

            let expected_modifiers = plus_parts.len().saturating_sub(1);

            if modifier_count == expected_modifiers && expected_modifiers > 0 {
                // ALL parts except last are modifiers → single chord with modifiers
                // e.g., "ctrl+t", "ctrl+shift+s"
                if let Some(parsed) = parse_single_chord(space_part) {
                    sequence.push(parsed);
                }
            } else {
                // Some parts are NOT modifiers → multi-key sequence
                // e.g., "g+g", "space+b+r"
                for part in plus_parts {
                    if let Some(parsed) = parse_single_chord(part) {
                        sequence.push(parsed);
                    }
                }
            }
        } else {
            // No '+' → simple single key
            if let Some(parsed) = parse_single_chord(space_part) {
                sequence.push(parsed);
            }
        }
    }

    sequence
}

/// Parse a single chord (possibly with modifiers like "ctrl+t" or just "t")
fn parse_single_chord(part: &str) -> Option<ParsedKey> {
    let mut modifiers = KeyModifiers::empty();
    let mut code = None;

    if part.contains('+') {
        // Has modifiers: "ctrl+t", "ctrl+shift+s"
        let components: Vec<&str> = part.split('+').collect();

        for component in components {
            match component.to_lowercase().as_str() {
                "ctrl" | "control" => modifiers |= KeyModifiers::CONTROL,
                "shift" => modifiers |= KeyModifiers::SHIFT,
                "alt" => modifiers |= KeyModifiers::ALT,
                "super" | "windows" | "cmd" => modifiers |= KeyModifiers::SUPER,
                "hyper" => modifiers |= KeyModifiers::HYPER,
                "meta" => modifiers |= KeyModifiers::META,
                key_str => {
                    // Not a modifier → must be the actual key
                    code = string_to_keycode(key_str);
                }
            }
        }
    } else {
        // Simple key without modifiers
        code = string_to_keycode(part);
    }

    code.map(|c| ParsedKey { code: c, modifiers })
}

fn is_compound_key(part: &str) -> bool {
    matches!(
        part.to_lowercase().as_str(),
        "esc"
            | "up"
            | "down"
            | "left"
            | "right"
            | "enter"
            | "backspace"
            | "delete"
            | "tab"
            | "backtab"
            | "home"
            | "end"
            | "pageup"
            | "pagedown"
            | "insert"
            | "space"
    )
}

fn parse_key_part(part: &str) -> Option<ParsedKey> {
    let mut modifiers = KeyModifiers::empty();
    let mut code = None;

    if part.contains('+') {
        // This handles modifiers like "ctrl+s", "super+shift+f5"
        let components: Vec<&str> = part.split('+').collect();

        for component in components {
            match component.to_lowercase().as_str() {
                "ctrl" | "control" => modifiers |= KeyModifiers::CONTROL,
                "shift" => modifiers |= KeyModifiers::SHIFT,
                "alt" => modifiers |= KeyModifiers::ALT,
                "super" | "windows" | "cmd" => modifiers |= KeyModifiers::SUPER,
                "hyper" => modifiers |= KeyModifiers::HYPER,
                "meta" => modifiers |= KeyModifiers::META,
                _ => {
                    // Last component is the key
                    code = string_to_keycode(component);
                }
            }
        }
    } else {
        // Simple key without modifiers
        code = string_to_keycode(part);
    }

    code.map(|code| ParsedKey { code, modifiers })
}
