// src/dialog/focus_intent.rs

#[derive(Debug, Clone)]
pub enum DialogFocusIntent {
    Show(Vec<String>),
    Hide,
}
