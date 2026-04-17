// src/pages/admin/admin/state.rs
use crate::define_buttons;
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusTarget, Focusable};
use crate::movement::{move_focus, MovementAction};
use crate::state::app::state::AppState;
use ratatui::widgets::ListState;

define_buttons!(AdminButton {
    AddTable,
    AddLogic,
    Logout
});

/// Section IDs for the admin panel - corresponds to FocusTarget::Section variants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminSection {
    Profiles,
    Tables,
}

/// Focus states for the admin panel
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AdminFocus {
    #[default]
    ProfilesPane,
    InsideProfilesList,
    Tables,
    InsideTablesList,
    Button1,
    Button2,
    Button3,
}

/// Full admin panel state (for logged-in admins)
#[derive(Default, Clone, Debug)]
pub struct AdminState {
    pub profiles: Vec<String>,
    pub profile_list_state: ListState,
    pub table_list_state: ListState,
    pub selected_profile_index: Option<usize>,
    pub selected_table_index: Option<usize>,
    pub current_focus: AdminFocus,
    pub focused_button_index: usize,
}

impl AdminState {
    pub fn get_selected_index(&self) -> Option<usize> {
        self.profile_list_state.selected()
    }

    pub fn get_selected_profile_name(&self) -> Option<&String> {
        self.profile_list_state
            .selected()
            .and_then(|i| self.profiles.get(i))
    }

    pub fn set_profiles(&mut self, new_profiles: Vec<String>) {
        let current_selection_index = self.profile_list_state.selected();
        self.profiles = new_profiles;

        if self.profiles.is_empty() {
            self.profile_list_state.select(None);
        } else {
            let new_selection = match current_selection_index {
                Some(index) => Some(index.min(self.profiles.len() - 1)),
                None => Some(0),
            };
            self.profile_list_state.select(new_selection);
        }
    }

    pub fn handle_movement(&mut self, app: &AppState, action: MovementAction) -> bool {
        use AdminFocus::*;

        const ORDER: [AdminFocus; 5] = [ProfilesPane, Tables, Button1, Button2, Button3];

        match (self.current_focus, action) {
            (ProfilesPane, MovementAction::Select) => {
                // Let FocusManager handle EnterSection - sync will update state
                return false;
            }
            (Tables, MovementAction::Select) => {
                // Let FocusManager handle EnterSection - sync will update state
                return false;
            }
            _ => {}
        }

        match self.current_focus {
            ProfilesPane | Tables | Button1 | Button2 | Button3 => {
                // Pane/button states - let FocusManager handle navigation
                match action {
                    MovementAction::Select => true, // Select is handled by AdminState
                    _ => false, // Let FocusManager handle Up/Down/Left/Right/Next/Previous
                }
            }
            InsideProfilesList => match action {
                MovementAction::Up | MovementAction::Down | MovementAction::Esc => {
                    false
                }
                MovementAction::Next | MovementAction::Previous => true,
                MovementAction::Select => false,
                _ => false,
            },
            InsideTablesList => {
                match action {
                    MovementAction::Up | MovementAction::Down | MovementAction::Esc => {
                        false
                    }
                    MovementAction::Next | MovementAction::Previous => true,
                    MovementAction::Select => false,
                    _ => false,
                }
            }
        }
    }

    /// Sync list selection based on FocusManager's current focus state.
    /// Call this at the start of rendering to ensure list selection matches focus.
    pub fn sync_from_focus_query(
        &mut self,
        app: &AppState,
        focus_query: &crate::focus_manager::FocusQuery,
    ) {
        use crate::focus_manager::FocusTarget;

        match &focus_query.current {
            Some(FocusTarget::SectionItem { section: 0, item }) => {
                // Inside Profiles section
                self.current_focus = AdminFocus::InsideProfilesList;
                if *item < self.profiles.len() {
                    self.profile_list_state.select(Some(*item));
                }
            }
            Some(FocusTarget::SectionItem { section: 1, item }) => {
                // Inside Tables section
                self.current_focus = AdminFocus::InsideTablesList;
                let table_count = self.get_table_count(app);
                if *item < table_count {
                    self.table_list_state.select(Some(*item));
                }
            }
            Some(FocusTarget::Section(0)) => {
                // FocusManager is on Profiles section (pane focused, not inside list)
                self.current_focus = AdminFocus::ProfilesPane;
                // Don't change list selection - pane focus doesn't select an item
            }
            Some(FocusTarget::Section(1)) => {
                // FocusManager is on Tables section (pane focused, not inside list)
                self.current_focus = AdminFocus::Tables;
                // Don't change list selection - pane focus doesn't select an item
            }
            Some(FocusTarget::Button(0)) => {
                self.current_focus = AdminFocus::Button1;
            }
            Some(FocusTarget::Button(1)) => {
                self.current_focus = AdminFocus::Button2;
            }
            Some(FocusTarget::Button(2)) => {
                self.current_focus = AdminFocus::Button3;
            }
            _ => {
                // Not inside a section - list selection stays as is
            }
        }
    }

    fn table_count_internal(&self) -> usize {
        let p_idx = self
            .selected_profile_index
            .or_else(|| self.profile_list_state.selected());
        p_idx
            .and_then(|pi| self.profiles.get(pi))
            .and_then(|name| {
                // Find the profile in app_state by name
                // Note: profiles stored by name, need to look up in profile_tree
                None::<usize> // Placeholder - actual lookup happens via app_state in handle_movement
            })
            .unwrap_or(0)
    }

    /// Get table count using app_state profile_tree (called from handle_movement)
    pub fn get_table_count(&self, app: &AppState) -> usize {
        let p_idx = self
            .selected_profile_index
            .or_else(|| self.profile_list_state.selected());
        p_idx
            .and_then(|pi| app.profile_tree.profiles.get(pi))
            .map(|p| p.tables.len())
            .unwrap_or(0)
    }
}

impl Focusable for AdminState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(AdminSection::Profiles as usize)
            .section(AdminSection::Tables as usize)
            .button(AdminButton::AddTable.index())
            .button(AdminButton::AddLogic.index())
            .button(AdminButton::Logout.index())
            .build()
    }
}
