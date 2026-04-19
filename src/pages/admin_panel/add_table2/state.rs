// src/pages/admin_panel/add_table2/state.rs

use crate::action_engine::canvas_action::{KeybindAction, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler;
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusTarget, Focusable};
use ratatui::widgets::ListState;

define_buttons!(AddTable2Button {
    Canvas,
    AddColumn,
    Save,
    DeleteSelected,
    Cancel
});

/// Section IDs for AddTable2 panes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddTable2Section {
    Columns,
    Indexes,
    Links,
}

/// Full state for AddTable2 page
#[derive(Debug, Clone)]
pub struct AddTable2State {
    pub profile_name: String,
    pub table_name: String,
    pub columns: Vec<String>,
    pub column_list_state: ListState,
    pub indexes: Vec<String>,
    pub index_list_state: ListState,
    pub links: Vec<String>,
    pub link_list_state: ListState,
}

impl Default for AddTable2State {
    fn default() -> Self {
        Self {
            profile_name: String::new(),
            table_name: String::new(),
            columns: Vec::new(),
            column_list_state: ListState::default(),
            indexes: Vec::new(),
            index_list_state: ListState::default(),
            links: Vec::new(),
            link_list_state: ListState::default(),
        }
    }
}

impl AddTable2State {
    pub fn new(profile_name: String) -> Self {
        Self {
            profile_name,
            ..Default::default()
        }
    }

    pub fn column_count(&self) -> usize {
        self.columns.len()
    }

    pub fn index_count(&self) -> usize {
        self.indexes.len()
    }

    pub fn link_count(&self) -> usize {
        self.links.len()
    }

    /// Sync list selection based on FocusManager's current focus state.
    pub fn sync_from_focus_query(&mut self, focus_query: &crate::focus_manager::FocusQuery) {
        use crate::focus_manager::FocusTarget;

        match &focus_query.current {
            Some(FocusTarget::SectionItem { section: 0, item }) => {
                if *item < self.columns.len() {
                    self.column_list_state.select(Some(*item));
                }
            }
            Some(FocusTarget::SectionItem { section: 1, item }) => {
                if *item < self.indexes.len() {
                    self.index_list_state.select(Some(*item));
                }
            }
            Some(FocusTarget::SectionItem { section: 2, item }) => {
                if *item < self.links.len() {
                    self.link_list_state.select(Some(*item));
                }
            }
            _ => {}
        }
    }
}

impl ActionHandler for AddTable2State {
    fn handle_action(&mut self, _focus: &FocusTarget, action: &ResolvedAction) -> anyhow::Result<Option<AppAction>> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save) => {
                // TODO: implement save logic
                Ok(None)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(Some(AppAction::Navigate(crate::buffer::AppView::Admin)))
            }
            _ => Ok(None),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<Option<AppAction>> {
        let Some(button) = AddTable2Button::from_index(index) else {
            return Ok(None);
        };

        match button {
            AddTable2Button::Save => {
                // TODO: implement save logic
                Ok(None)
            }
            AddTable2Button::DeleteSelected => {
                // TODO: implement delete selected logic
                Ok(None)
            }
            AddTable2Button::Cancel => Ok(Some(AppAction::Navigate(crate::buffer::AppView::Admin))),
            AddTable2Button::Canvas | AddTable2Button::AddColumn => Ok(None),
        }
    }
}

impl Focusable for AddTable2State {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(AddTable2Section::Columns as usize)
            .section(AddTable2Section::Indexes as usize)
            .section(AddTable2Section::Links as usize)
            .button(AddTable2Button::Canvas.index())
            .button(AddTable2Button::AddColumn.index())
            .button(AddTable2Button::Save.index())
            .button(AddTable2Button::DeleteSelected.index())
            .button(AddTable2Button::Cancel.index())
            .build()
    }
}
