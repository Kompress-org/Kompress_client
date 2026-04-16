// src/pages/admin_panel/add_table2/state.rs

use crate::define_buttons;
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusTarget, Focusable};

define_buttons!(AddTable2Button { Submit, Cancel });

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AddTable2Focus {
    #[default]
    ProfilesPane,
    TablesPane,
    SubmitButton,
    CancelButton,
}

#[derive(Debug, Clone, Default)]
pub struct AddTable2State {
    pub profile_name: String,
    pub table_name: String,
    pub columns: Vec<String>,
    pub current_focus: AddTable2Focus,
}

impl AddTable2State {
    pub fn new(profile_name: String) -> Self {
        Self {
            profile_name,
            ..Default::default()
        }
    }
}

impl Focusable for AddTable2State {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .button(AddTable2Button::Submit.index())
            .button(AddTable2Button::Cancel.index())
            .build()
    }
}