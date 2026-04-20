// src/fullscreen_pane/state.rs

use ratatui::widgets::ListState;

#[derive(Debug, Clone)]
pub struct FullscreenPaneState {
    pub title: String,
    pub list_state: ListState,
}

impl FullscreenPaneState {
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            list_state: ListState::default(),
        }
    }

    pub fn with_items(title: &str, item_count: usize) -> Self {
        let mut state = Self::new(title);
        if item_count > 0 {
            state.list_state.select(Some(0));
        }
        state
    }

    pub fn selected(&self) -> Option<usize> {
        self.list_state.selected()
    }

    pub fn select(&mut self, index: Option<usize>) {
        self.list_state.select(index);
    }

    pub fn move_up(&mut self, item_count: usize) {
        if item_count == 0 {
            return;
        }
        let current = self.list_state.selected().unwrap_or(0);
        let new = if current == 0 {
            item_count - 1
        } else {
            current - 1
        };
        self.list_state.select(Some(new));
    }

    pub fn move_down(&mut self, item_count: usize) {
        if item_count == 0 {
            return;
        }
        let current = self.list_state.selected().unwrap_or(0);
        let new = (current + 1) % item_count;
        self.list_state.select(Some(new));
    }
}

impl Default for FullscreenPaneState {
    fn default() -> Self {
        Self {
            title: String::new(),
            list_state: ListState::default(),
        }
    }
}
