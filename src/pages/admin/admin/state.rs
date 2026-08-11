// src/pages/admin/admin/state.rs
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::interaction::action::{
    KeybindAction, KeybindActionCommand, ResolvedAction,
};
use crate::state::app::state::AppState;
use ratatui::widgets::ListState;
use tui_pages::define_buttons;

define_buttons!(AdminButton {
    AddLogic,
    AddValidation,
    AddRule,
    AddTable,
    Import,
    Export,
    ChangePassword,
    ResetPassword,
    Logout
});

/// Section IDs for the admin panel - corresponds to FocusTarget::Section variants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminSection {
    Profiles,
    Tables,
    Columns,
}

/// Focus states for the admin panel
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AdminFocus {
    #[default]
    ProfilesPane,
    InsideProfilesList,
    Tables,
    InsideTablesList,
    ColumnsPane,
    InsideColumnsList,
    Button1,
    Button2,
    Button3,
    Button4,
    Button5,
    Button6,
    Button7,
    Button8,
    Button9,
}

/// Full admin panel state (for logged-in admins)
#[derive(Default, Clone, Debug)]
pub struct AdminState {
    pub profiles: Vec<String>,
    pub current_tables: Vec<AdminTableEntry>,
    pub current_columns: Vec<String>,
    pub current_columns_table_id: Option<i64>,
    pub profile_list_state: ListState,
    pub table_list_state: ListState,
    pub column_list_state: ListState,
    pub selected_profile_index: Option<usize>,
    pub selected_table_index: Option<usize>,
    pub selected_table_indices: Vec<usize>,
    pub selected_column_index: Option<usize>,
    pub current_focus: AdminFocus,
    pub focused_button_index: usize,
}

#[derive(Default, Clone, Debug)]
pub struct AdminTableEntry {
    pub id: i64,
    pub name: String,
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

    pub fn set_current_tables(&mut self, new_tables: Vec<AdminTableEntry>) {
        self.current_tables = new_tables;
        match self.table_list_state.selected() {
            Some(index) if index >= self.current_tables.len() => {
                self.table_list_state
                    .select(self.current_tables.len().checked_sub(1));
            }
            None if !self.current_tables.is_empty() => {
                self.table_list_state.select(Some(0));
            }
            _ => {}
        }
        if self.current_tables.is_empty() {
            self.table_list_state.select(None);
            self.selected_table_index = None;
            self.selected_table_indices.clear();
            self.clear_current_columns();
        } else if self
            .selected_table_index
            .is_some_and(|index| index >= self.current_tables.len())
        {
            self.selected_table_index = None;
            self.clear_current_columns();
        }
        self.selected_table_indices
            .retain(|index| *index < self.current_tables.len());
    }

    pub fn set_current_columns(&mut self, table_id: i64, new_columns: Vec<String>) {
        let table_changed = self.current_columns_table_id != Some(table_id);
        let columns_changed = self.current_columns != new_columns;

        self.current_columns_table_id = Some(table_id);
        self.current_columns = new_columns;

        if table_changed || columns_changed {
            self.selected_column_index = None;
        }

        match self.column_list_state.selected() {
            Some(index) if index >= self.current_columns.len() => {
                self.column_list_state
                    .select(self.current_columns.len().checked_sub(1));
            }
            None if !self.current_columns.is_empty() => {
                self.column_list_state.select(Some(0));
            }
            _ => {}
        }

        if self.current_columns.is_empty() {
            self.column_list_state.select(None);
        }
    }

    pub fn clear_current_columns(&mut self) {
        self.current_columns.clear();
        self.current_columns_table_id = None;
        self.column_list_state.select(None);
        self.selected_column_index = None;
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
                } else {
                    self.profile_list_state.select(None);
                }
            }
            Some(FocusTarget::SectionItem { section: 1, item }) => {
                // Inside Tables section
                self.current_focus = AdminFocus::InsideTablesList;
                let table_count = self.get_table_count(app);

                // Only select if there's actually a profile selected (table_count > 0)
                // Otherwise clear the selection to avoid stale state
                if table_count > 0 && *item < table_count {
                    self.table_list_state.select(Some(*item));
                } else {
                    self.table_list_state.select(None);
                }
            }
            Some(FocusTarget::SectionItem { section: 2, item }) => {
                self.current_focus = AdminFocus::InsideColumnsList;
                if *item < self.current_columns.len() {
                    self.column_list_state.select(Some(*item));
                } else {
                    self.column_list_state.select(None);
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
            Some(FocusTarget::Section(2)) => {
                self.current_focus = AdminFocus::ColumnsPane;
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
            Some(FocusTarget::Button(3)) => {
                self.current_focus = AdminFocus::Button4;
            }
            Some(FocusTarget::Button(4)) => {
                self.current_focus = AdminFocus::Button5;
            }
            Some(FocusTarget::Button(5)) => {
                self.current_focus = AdminFocus::Button6;
            }
            Some(FocusTarget::Button(6)) => {
                self.current_focus = AdminFocus::Button7;
            }
            Some(FocusTarget::Button(7)) => {
                self.current_focus = AdminFocus::Button8;
            }
            Some(FocusTarget::Button(8)) => {
                self.current_focus = AdminFocus::Button9;
            }
            _ => {
                // Not inside a section - list selection stays as is
            }
        }
    }

    /// Get table count using app_state profile_tree.
    pub fn get_table_count(&self, app: &AppState) -> usize {
        let p_idx = self
            .selected_profile_index
            .or_else(|| self.profile_list_state.selected());
        if let Some(pi) = p_idx {
            app.profile_tree
                .profiles
                .get(pi)
                .map(|p| p.tables.len())
                .unwrap_or(0)
        } else {
            // No profile selected - return total count of all tables
            app.profile_tree
                .profiles
                .iter()
                .map(|p| p.tables.len())
                .sum()
        }
    }

    pub fn get_column_count(&self) -> usize {
        self.current_columns.len()
    }

    pub fn selected_table_names(&self) -> Vec<String> {
        let selected_indices = if self.selected_table_indices.is_empty() {
            self.selected_table_index.into_iter().collect::<Vec<_>>()
        } else {
            self.selected_table_indices.clone()
        };

        selected_indices
            .iter()
            .filter_map(|index| self.current_tables.get(*index))
            .map(|table| table.name.clone())
            .collect()
    }

    /// Validate that a profile and at least one table are selected for an
    /// import/export flow. On success returns `(profile_name, "table_a, table_b")`;
    /// on failure returns the dialog [`PageActionResult`] to surface to the user.
    fn import_export_target(&self) -> Result<(String, String), PageActionResult> {
        let Some(profile_name) = self
            .selected_profile_index
            .and_then(|index| self.profiles.get(index))
            .cloned()
        else {
            return Err(PageActionResult::app(AppAction::ShowDialog {
                title: crate::tr!("dialog-no-profile-selected-title"),
                message: crate::tr!("admin-select-profile-import-export"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: crate::ui::handlers::context::DialogPurpose::AdminAddTableNeedsProfile,
            }));
        };

        let table_names = self.selected_table_names();
        if table_names.is_empty() {
            return Err(PageActionResult::app(AppAction::ShowDialog {
                title: crate::tr!("dialog-no-table-selected-title"),
                message: crate::tr!("admin-select-table-import-export"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
            }));
        }

        Ok((profile_name, table_names.join(", ")))
    }
}

impl Focusable for AdminState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(AdminSection::Profiles as usize)
            .section(AdminSection::Tables as usize)
            .section(AdminSection::Columns as usize)
            .button(AdminButton::AddLogic.index())
            .button(AdminButton::AddValidation.index())
            .button(AdminButton::AddRule.index())
            .button(AdminButton::AddTable.index())
            .button(AdminButton::Import.index())
            .button(AdminButton::Export.index())
            .button(AdminButton::ChangePassword.index())
            .button(AdminButton::ResetPassword.index())
            .button(AdminButton::Logout.index())
            .build()
    }
}

impl ActionHandler for AdminState {
    fn handle_action(
        &mut self,
        app_state: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        if matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggle
            ))
        ) {
            if matches!(focus, FocusTarget::Picker) {
                return Ok(PageActionResult::focus(FocusIntent::ClearOverlay));
            }

            return Ok(PageActionResult::app(AppAction::OpenAdminPicker));
        }

        match action {
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => match focus {
                    FocusTarget::Section(section) => {
                        let item_count = match section {
                            0 => self.profiles.len(),
                            1 => self.get_table_count(app_state),
                            2 => self.get_column_count(),
                            _ => 0,
                        };
                        if *section == AdminSection::Columns as usize
                            && self.selected_table_index.is_none()
                        {
                            return Ok(PageActionResult::app(AppAction::ShowDialog {
                                title: crate::tr!("dialog-no-table-selected-title"),
                                message: crate::tr!("admin-select-table-for-column"),
                                buttons: vec![crate::tr!("common-ok")],
                                purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                            }));
                        }
                        if item_count == 0 {
                            return Ok(PageActionResult::unhandled());
                        }
                        Ok(PageActionResult::focus(FocusIntent::EnterSection {
                            item_count,
                        }))
                    }
                    FocusTarget::SectionItem { section: 0, .. } => {
                        let item_to_select = self.profile_list_state.selected();
                        if let Some(idx) = item_to_select {
                            if self.selected_profile_index == Some(idx) {
                                self.selected_profile_index = None;
                            } else {
                                self.selected_profile_index = Some(idx);
                            }
                            self.selected_table_index = None;
                            self.selected_table_indices.clear();
                            self.selected_column_index = None;
                            self.clear_current_columns();
                        }
                        Ok(PageActionResult::none())
                    }
                    FocusTarget::SectionItem { section: 1, .. } => {
                        if self.selected_profile_index.is_none() {
                            self.selected_table_index = None;
                            return Ok(PageActionResult::app(AppAction::ShowDialog {
                                        title: crate::tr!("dialog-no-profile-selected-title"),
                                        message: crate::tr!("admin-select-profile-for-table"),
                                        buttons: vec![crate::tr!("common-ok")],
                                        purpose: crate::ui::handlers::context::DialogPurpose::AdminAddTableNeedsProfile,
                                    }));
                        }
                        let item_to_select = self.table_list_state.selected();
                        if let Some(idx) = item_to_select {
                            if let Some(position) = self
                                .selected_table_indices
                                .iter()
                                .position(|index| *index == idx)
                            {
                                self.selected_table_indices.remove(position);
                                if self.selected_table_index == Some(idx) {
                                    self.selected_table_index =
                                        self.selected_table_indices.last().copied();
                                    self.selected_column_index = None;
                                    self.clear_current_columns();
                                }
                            } else {
                                self.selected_table_indices.push(idx);
                                self.selected_table_index = Some(idx);
                                self.selected_column_index = None;
                                self.clear_current_columns();
                            }
                        }
                        Ok(PageActionResult::none())
                    }
                    FocusTarget::SectionItem { section: 2, .. } => {
                        if self.selected_table_index.is_none() {
                            self.selected_column_index = None;
                            return Ok(PageActionResult::app(AppAction::ShowDialog {
                                title: crate::tr!("dialog-no-table-selected-title"),
                                message: crate::tr!("admin-select-table-for-column"),
                                buttons: vec![crate::tr!("common-ok")],
                                purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                            }));
                        }
                        let item_to_select = self.column_list_state.selected();
                        if let Some(idx) = item_to_select {
                            if self.selected_column_index == Some(idx) {
                                self.selected_column_index = None;
                            } else {
                                self.selected_column_index = Some(idx);
                            }
                        }
                        Ok(PageActionResult::none())
                    }
                _ => Ok(PageActionResult::unhandled()),
            },
            _ => Ok(PageActionResult::unhandled()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let button = match AdminButton::from_index(index) {
            Some(b) => b,
            None => return Ok(PageActionResult::unhandled()),
        };

        match button {
            AdminButton::AddLogic => {
                let Some(profile_name) = self
                    .selected_profile_index
                    .and_then(|index| self.profiles.get(index))
                    .cloned()
                else {
                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-profile-selected-title"),
                        message: crate::tr!("admin-select-profile-add-logic"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose:
                            crate::ui::handlers::context::DialogPurpose::AdminAddTableNeedsProfile,
                    }));
                };

                let Some(table_index) = self.selected_table_index else {
                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-table-selected-title"),
                        message: crate::tr!("admin-select-table-add-logic"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                let Some(table) = self.current_tables.get(table_index).cloned() else {
                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-table-selected-title"),
                        message: crate::tr!("admin-table-unavailable"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                let Some(column_index) = self.selected_column_index else {
                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-column-selected-title"),
                        message: crate::tr!("admin-select-column-add-logic"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                let Some(target_column) = self.current_columns.get(column_index).cloned() else {
                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-column-selected-title"),
                        message: crate::tr!("admin-column-unavailable"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                Ok(PageActionResult::app(AppAction::OpenAddLogic {
                    profile_name,
                    table_id: table.id,
                    table_name: table.name,
                    target_column,
                }))
            }
            AdminButton::AddValidation => {
                let Some(profile_name) = self
                    .selected_profile_index
                    .and_then(|index| self.profiles.get(index))
                    .cloned()
                else {
                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-profile-selected-title"),
                        message: crate::tr!("admin-select-profile-add-validation"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose:
                            crate::ui::handlers::context::DialogPurpose::AdminAddTableNeedsProfile,
                    }));
                };

                let Some(table_index) = self.selected_table_index else {
                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-table-selected-title"),
                        message: crate::tr!("admin-select-table-add-validation"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                let Some(table) = self.current_tables.get(table_index).cloned() else {
                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-table-selected-title"),
                        message: crate::tr!("admin-table-unavailable"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                Ok(PageActionResult::app(AppAction::OpenAddValidation {
                    profile_name,
                    table_id: table.id,
                    table_name: table.name,
                    target_column: self
                        .selected_column_index
                        .and_then(|index| self.current_columns.get(index))
                        .cloned()
                        .unwrap_or_default(),
                }))
            }
            AdminButton::AddRule => Ok(PageActionResult::app(AppAction::OpenAddValidationSet {
                profile_name: String::new(),
            })),
            AdminButton::AddTable => {
                if let Some(profile_name) = self
                    .selected_profile_index
                    .and_then(|index| self.profiles.get(index))
                    .cloned()
                {
                    Ok(PageActionResult::app(AppAction::OpenAddTable {
                        profile_name,
                    }))
                } else {
                    Ok(PageActionResult::app(AppAction::OpenAddTable {
                        profile_name: String::new(),
                    }))
                }
            }
            AdminButton::Import => {
                let profile_name = self
                    .selected_profile_index
                    .and_then(|index| self.profiles.get(index))
                    .cloned()
                    .unwrap_or_default();
                let table_names = if profile_name.is_empty() {
                    Vec::new()
                } else if self.selected_table_indices.is_empty() {
                    self.current_tables
                        .iter()
                        .map(|table| table.name.clone())
                        .collect()
                } else {
                    self.selected_table_indices
                        .iter()
                        .filter_map(|index| self.current_tables.get(*index))
                        .map(|table| table.name.clone())
                        .collect()
                };
                Ok(PageActionResult::app(AppAction::OpenImport {
                    profile_name,
                    table_name: table_names.join(", "),
                }))
            }
            AdminButton::Export => Ok(match self.import_export_target() {
                Ok((profile_name, table_name)) => PageActionResult::app(AppAction::OpenExport {
                    profile_name,
                    table_name,
                }),
                Err(dialog) => dialog,
            }),
            AdminButton::Logout => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Intro,
            ))),
            AdminButton::ChangePassword => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::ChangePassword,
            ))),
            AdminButton::ResetPassword => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::ResetPassword,
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;

    fn make_state() -> AdminState {
        AdminState {
            profiles: vec!["finance".to_string()],
            current_tables: vec![
                AdminTableEntry {
                    id: 7,
                    name: "invoice".to_string(),
                },
                AdminTableEntry {
                    id: 8,
                    name: "customer".to_string(),
                },
            ],
            current_columns: vec!["total".to_string(), "tax".to_string()],
            selected_profile_index: Some(0),
            selected_table_index: Some(0),
            ..AdminState::default()
        }
    }

    fn make_app_state() -> Result<AppState> {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (change_password_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_validation_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let (import_tx, _) = tokio::sync::mpsc::channel(1);

        AppState::new(
            login_tx,
            register_tx,
            change_password_tx,
            save_table_tx,
            save_logic_tx,
            save_validation_tx,
            save_form_tx,
            import_tx,
        )
    }

    #[test]
    fn add_logic_requires_selected_column() {
        let mut state = make_state();

        let result = state.handle_button(AdminButton::AddLogic.index()).unwrap();

        match result.app_action {
            Some(AppAction::ShowDialog { title, message, .. }) => {
                assert_eq!(title, "No Column Selected");
                assert_eq!(message, "Please select a column first to add logic.");
            }
            other => panic!("expected missing-column dialog, got {:?}", other),
        }
    }

    #[test]
    fn add_logic_uses_selected_column_from_admin_panel() {
        let mut state = make_state();
        state.selected_column_index = Some(1);

        let result = state.handle_button(AdminButton::AddLogic.index()).unwrap();

        match result.app_action {
            Some(AppAction::OpenAddLogic {
                profile_name,
                table_id,
                table_name,
                target_column,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_id, 7);
                assert_eq!(table_name, "invoice");
                assert_eq!(target_column, "tax");
            }
            other => panic!("expected open-add-logic action, got {:?}", other),
        }
    }

    #[test]
    fn selecting_tables_keeps_active_table_single_but_tracks_multiple() {
        let mut state = make_state();
        let app_state = make_app_state().expect("app state should build");

        state.table_list_state.select(Some(0));
        let _ = state
            .handle_action(
                &app_state,
                &FocusTarget::SectionItem {
                    section: AdminSection::Tables as usize,
                    item: 0,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .unwrap();
        state.table_list_state.select(Some(1));
        let _ = state
            .handle_action(
                &app_state,
                &FocusTarget::SectionItem {
                    section: AdminSection::Tables as usize,
                    item: 1,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .unwrap();

        assert_eq!(state.selected_table_index, Some(1));
        assert_eq!(state.selected_table_indices, vec![0, 1]);
    }

    #[test]
    fn export_uses_all_selected_tables() {
        let mut state = make_state();
        state.selected_table_indices = vec![0, 1];

        let result = state.handle_button(AdminButton::Export.index()).unwrap();

        match result.app_action {
            Some(AppAction::OpenExport {
                profile_name,
                table_name,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_name, "invoice, customer");
            }
            other => panic!("expected open-export action, got {:?}", other),
        }
    }

    #[test]
    fn import_uses_all_selected_tables() {
        let mut state = make_state();
        state.selected_table_indices = vec![0, 1];

        let result = state.handle_button(AdminButton::Import.index()).unwrap();

        match result.app_action {
            Some(AppAction::OpenImport {
                profile_name,
                table_name,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_name, "invoice, customer");
            }
            other => panic!("expected open-import action, got {:?}", other),
        }
    }

    #[test]
    fn import_with_profile_only_uses_all_profile_tables() {
        let mut state = make_state();

        let result = state.handle_button(AdminButton::Import.index()).unwrap();

        match result.app_action {
            Some(AppAction::OpenImport {
                profile_name,
                table_name,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_name, "invoice, customer");
            }
            other => panic!("expected open-import action, got {:?}", other),
        }
    }

    #[test]
    fn add_validation_uses_selected_column_from_admin_panel() {
        let mut state = make_state();
        state.selected_column_index = Some(0);

        let result = state
            .handle_button(AdminButton::AddValidation.index())
            .unwrap();

        match result.app_action {
            Some(AppAction::OpenAddValidation {
                profile_name,
                table_id,
                table_name,
                target_column,
            }) => {
                assert_eq!(profile_name, "finance");
                assert_eq!(table_id, 7);
                assert_eq!(table_name, "invoice");
                assert_eq!(target_column, "total");
            }
            other => panic!("expected open-add-validation action, got {:?}", other),
        }
    }

    #[test]
    fn add_rule_opens_rules_page_for_selected_profile() {
        let mut state = make_state();

        let result = state.handle_button(AdminButton::AddRule.index()).unwrap();

        match result.app_action {
            Some(AppAction::OpenAddValidationSet { profile_name }) => {
                assert_eq!(profile_name, "");
            }
            other => panic!("expected open-add-validation-set action, got {:?}", other),
        }
    }

    #[test]
    fn add_rule_opens_rules_page_without_selected_profile() {
        let mut state = make_state();
        state.selected_profile_index = None;

        let result = state.handle_button(AdminButton::AddRule.index()).unwrap();

        match result.app_action {
            Some(AppAction::OpenAddValidationSet { profile_name }) => {
                assert_eq!(profile_name, "");
            }
            other => panic!("expected open-add-validation-set action, got {:?}", other),
        }
    }

    #[test]
    fn add_table_without_selected_profile_opens_new_profile_flow() {
        let mut state = make_state();
        state.selected_profile_index = None;

        let result = state.handle_button(AdminButton::AddTable.index()).unwrap();

        match result.app_action {
            Some(AppAction::OpenAddTable { profile_name }) => {
                assert!(profile_name.is_empty());
            }
            other => panic!("expected open-add-table action, got {:?}", other),
        }
    }

    #[test]
    fn picker_toggle_requests_admin_picker_side_effect() {
        let mut state = make_state();
        let app_state = make_app_state().expect("app state should build");

        let result = state
            .handle_action(
                &app_state,
                &FocusTarget::Section(AdminSection::Profiles as usize),
                &ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::PickerToggle,
                )),
            )
            .unwrap();

        assert!(matches!(
            result.app_action,
            Some(AppAction::OpenAdminPicker)
        ));
        assert!(result.focus_intent.is_none());
    }
}
