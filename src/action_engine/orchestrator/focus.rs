// src/action_engine/orchestrator/focus.rs
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FocusIdentity {
    Sidebar,
    CanvasField(usize),
    /// Generic UI elements (Buttons, Tabs, etc.) identified by a unique string
    UIElement(String),
    CommandBar,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FocusManager {
    /// Ordered list of focusable targets on the current screen
    pub targets: Vec<FocusIdentity>,
    /// Index into the targets vector
    pub active_index: usize,
    /// Persistent focus for the sidebar (separate from page content)
    pub sidebar_active: bool,
}

impl FocusManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a set of targets for page context
    pub fn register_targets(&mut self, new_targets: Vec<FocusIdentity>) {
        self.targets = new_targets;
        // Keep index in bounds if targets changed, otherwise keep it
        if self.active_index >= self.targets.len() {
            self.active_index = 0;
        }
    }

    pub fn current_target(&self) -> Option<&FocusIdentity> {
        if self.sidebar_active {
            return Some(&FocusIdentity::Sidebar);
        }
        self.targets.get(self.active_index)
    }

    pub fn next(&mut self) {
        if !self.targets.is_empty() {
            self.active_index = (self.active_index + 1) % self.targets.len();
        }
    }

    pub fn prev(&mut self) {
        if !self.targets.is_empty() {
            if self.active_index == 0 {
                self.active_index = self.targets.len() - 1;
            } else {
                self.active_index -= 1;
            }
        }
    }

    pub fn is_focused(&self, identity: &FocusIdentity) -> bool {
        if let Some(current) = self.current_target() {
            current == identity
        } else {
            false
        }
    }
    
    pub fn set_focus(&mut self, identity: FocusIdentity) {
        if let Some(pos) = self.targets.iter().position(|t| t == &identity) {
            self.active_index = pos;
            self.sidebar_active = false;
        } else if identity == FocusIdentity::Sidebar {
            self.sidebar_active = true;
        }
    }


    /// Universal logic for moving focus based on direction or sequence.
    /// Returns true if focus actually changed.
    pub fn handle_navigation(&mut self, action: &str) {
        if self.targets.is_empty() { return; }

        match action {
            "nav_next" | "nav_down" | "nav_right" => {
                self.active_index = (self.active_index + 1) % self.targets.len();
            }
            "nav_prev" | "nav_up" | "nav_left" => {
                if self.active_index == 0 {
                    self.active_index = self.targets.len() - 1;
                } else {
                    self.active_index -= 1;
                }
            }
            _ => {}
        }
    } 
}
