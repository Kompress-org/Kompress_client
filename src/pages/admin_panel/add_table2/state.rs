// src/pages/admin_panel/add_table2/state.rs

use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::ActionHandler;
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusTarget, Focusable};
use crate::action_engine::canvas_action::{KeybindAction, ResolvedAction};

define_buttons!(AddTable2Button { ColumnsTable, Canvas, AddColumn, IndexesTable, LinksTable, Save, DeleteSelected, Cancel });

#[derive(Debug, Clone, Default)]
pub struct AddTable2State {
    pub profile_name: String,
    pub table_name: String,
    pub columns: Vec<String>,
}

impl AddTable2State {
    pub fn new(profile_name: String) -> Self {
        Self {
            profile_name,
            ..Default::default()
        }
    }
}

impl ActionHandler for AddTable2State {
    fn handle_action(&mut self, action: &ResolvedAction) -> anyhow::Result<Option<AppAction>> {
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
            AddTable2Button::Cancel => {
                Ok(Some(AppAction::Navigate(crate::buffer::AppView::Admin)))
            }
            AddTable2Button::ColumnsTable
            | AddTable2Button::Canvas
            | AddTable2Button::AddColumn
            | AddTable2Button::IndexesTable
            | AddTable2Button::LinksTable => {
                Ok(None)
            }
        }
    }
}

impl Focusable for AddTable2State {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .button(AddTable2Button::ColumnsTable.index())
            .button(AddTable2Button::Canvas.index())
            .button(AddTable2Button::AddColumn.index())
            .button(AddTable2Button::IndexesTable.index())
            .button(AddTable2Button::LinksTable.index())
            .button(AddTable2Button::Save.index())
            .button(AddTable2Button::DeleteSelected.index())
            .button(AddTable2Button::Cancel.index())
            .build()
    }
}