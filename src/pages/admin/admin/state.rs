// src/pages/admin/admin/state.rs
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::ClientPageSpec;
use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::interaction::action::{KeybindAction, KeybindActionCommand, ResolvedAction};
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
    Logout
});

/// Section IDs for the admin panel - corresponds to FocusTarget::Section variants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminSection {
    Profiles,
    Tables,
    Columns,
}

impl AdminSection {
    pub const fn id(self) -> tui_pages::SectionId {
        tui_pages::SectionId(self as usize)
    }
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
            Some(FocusTarget::SectionItem {
                section: tui_pages::SectionId(0),
                item,
            }) => {
                // Inside Profiles section
                self.current_focus = AdminFocus::InsideProfilesList;
                if *item < self.profiles.len() {
                    self.profile_list_state.select(Some(*item));
                } else {
                    self.profile_list_state.select(None);
                }
            }
            Some(FocusTarget::SectionItem {
                section: tui_pages::SectionId(1),
                item,
            }) => {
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
            Some(FocusTarget::SectionItem {
                section: tui_pages::SectionId(2),
                item,
            }) => {
                self.current_focus = AdminFocus::InsideColumnsList;
                if *item < self.current_columns.len() {
                    self.column_list_state.select(Some(*item));
                } else {
                    self.column_list_state.select(None);
                }
            }
            Some(FocusTarget::Section(tui_pages::SectionId(0))) => {
                // FocusManager is on Profiles section (pane focused, not inside list)
                self.current_focus = AdminFocus::ProfilesPane;
                // Don't change list selection - pane focus doesn't select an item
            }
            Some(FocusTarget::Section(tui_pages::SectionId(1))) => {
                // FocusManager is on Tables section (pane focused, not inside list)
                self.current_focus = AdminFocus::Tables;
                // Don't change list selection - pane focus doesn't select an item
            }
            Some(FocusTarget::Section(tui_pages::SectionId(2))) => {
                self.current_focus = AdminFocus::ColumnsPane;
            }
            Some(FocusTarget::Button(crate::focus_manager::Control::Button(
                crate::focus_manager::PageButton::Admin(AdminButton::AddLogic),
            ))) => {
                self.current_focus = AdminFocus::Button1;
            }
            Some(FocusTarget::Button(crate::focus_manager::Control::Button(
                crate::focus_manager::PageButton::Admin(AdminButton::AddValidation),
            ))) => {
                self.current_focus = AdminFocus::Button2;
            }
            Some(FocusTarget::Button(crate::focus_manager::Control::Button(
                crate::focus_manager::PageButton::Admin(AdminButton::AddRule),
            ))) => {
                self.current_focus = AdminFocus::Button3;
            }
            Some(FocusTarget::Button(crate::focus_manager::Control::Button(
                crate::focus_manager::PageButton::Admin(AdminButton::AddTable),
            ))) => {
                self.current_focus = AdminFocus::Button4;
            }
            Some(FocusTarget::Button(crate::focus_manager::Control::Button(
                crate::focus_manager::PageButton::Admin(AdminButton::Import),
            ))) => {
                self.current_focus = AdminFocus::Button5;
            }
            Some(FocusTarget::Button(crate::focus_manager::Control::Button(
                crate::focus_manager::PageButton::Admin(AdminButton::Export),
            ))) => {
                self.current_focus = AdminFocus::Button6;
            }
            Some(FocusTarget::Button(crate::focus_manager::Control::Button(
                crate::focus_manager::PageButton::Admin(AdminButton::Logout),
            ))) => {
                self.current_focus = AdminFocus::Button7;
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
    /// on failure returns the dialog [`PageOutcome`] to surface to the user.
    fn import_export_target(&self) -> Result<(String, String), PageOutcome> {
        let Some(profile_name) = self
            .selected_profile_index
            .and_then(|index| self.profiles.get(index))
            .cloned()
        else {
            return Err(crate::executor::handler::app(AppAction::ShowDialog {
                title: crate::tr!("dialog-no-profile-selected-title"),
                message: crate::tr!("admin-select-profile-import-export"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: crate::ui::handlers::context::DialogPurpose::AdminAddTableNeedsProfile,
            }));
        };

        let table_names = self.selected_table_names();
        if table_names.is_empty() {
            return Err(crate::executor::handler::app(AppAction::ShowDialog {
                title: crate::tr!("dialog-no-table-selected-title"),
                message: crate::tr!("admin-select-table-import-export"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
            }));
        }

        Ok((profile_name, table_names.join(", ")))
    }
}

impl AdminState {
    pub fn page_spec(
        &self,
        app: &crate::state::app::state::AppState,
    ) -> crate::focus_manager::ClientPageSpec {
        ClientPageSpec::new()
            .section(AdminSection::Profiles.id(), self.profiles.len())
            .section(AdminSection::Tables.id(), self.get_table_count(app))
            .section(AdminSection::Columns.id(), self.get_column_count())
            .button(
                AdminButton::AddLogic.into(),
                ResolvedAction::Activate(AdminButton::AddLogic.into()),
            )
            .button(
                AdminButton::AddValidation.into(),
                ResolvedAction::Activate(AdminButton::AddValidation.into()),
            )
            .button(
                AdminButton::AddRule.into(),
                ResolvedAction::Activate(AdminButton::AddRule.into()),
            )
            .button(
                AdminButton::AddTable.into(),
                ResolvedAction::Activate(AdminButton::AddTable.into()),
            )
            .button(
                AdminButton::Import.into(),
                ResolvedAction::Activate(AdminButton::Import.into()),
            )
            .button(
                AdminButton::Export.into(),
                ResolvedAction::Activate(AdminButton::Export.into()),
            )
            .button(
                AdminButton::Logout.into(),
                ResolvedAction::Activate(AdminButton::Logout.into()),
            )
    }
}

impl ActionHandler for AdminState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        if matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::PickerToggle
            ))
        ) {
            if matches!(
                focus,
                FocusTarget::Overlay(crate::focus_manager::Control::Picker)
            ) {
                return Ok(crate::executor::handler::focus(FocusIntent::ClearOverlay));
            }

            return Ok(crate::executor::handler::app(AppAction::OpenAdminPicker));
        }

        match action {
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => match focus {
                FocusTarget::Section(section) => {
                    if *section == AdminSection::Columns.id() && self.selected_table_index.is_none()
                    {
                        return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                            title: crate::tr!("dialog-no-table-selected-title"),
                            message: crate::tr!("admin-select-table-for-column"),
                            buttons: vec![crate::tr!("common-ok")],
                            purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                        }));
                    }
                    Ok(PageOutcome::continue_routing())
                }
                FocusTarget::SectionItem {
                    section: tui_pages::SectionId(0),
                    ..
                } => {
                    let item_to_select = self.profile_list_state.selected();
                    let Some(idx) = item_to_select else {
                        return Ok(PageOutcome::continue_routing());
                    };
                    let profile_name = if self.selected_profile_index == Some(idx) {
                        self.selected_profile_index = None;
                        None
                    } else {
                        self.selected_profile_index = Some(idx);
                        self.profiles.get(idx).cloned()
                    };
                    self.selected_table_index = None;
                    self.selected_table_indices.clear();
                    self.selected_column_index = None;
                    self.clear_current_columns();
                    Ok(crate::executor::handler::app(
                        AppAction::SetSelectedProfile { profile_name },
                    ))
                }
                FocusTarget::SectionItem {
                    section: tui_pages::SectionId(1),
                    ..
                } => {
                    if self.selected_profile_index.is_none() {
                        self.selected_table_index = None;
                        return Ok(crate::executor::handler::app(AppAction::ShowDialog {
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
                    Ok(PageOutcome::none())
                }
                FocusTarget::SectionItem {
                    section: tui_pages::SectionId(2),
                    ..
                } => {
                    if self.selected_table_index.is_none() {
                        self.selected_column_index = None;
                        return Ok(crate::executor::handler::app(AppAction::ShowDialog {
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
                    Ok(PageOutcome::none())
                }
                _ => Ok(PageOutcome::continue_routing()),
            },
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::Admin(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            AdminButton::AddLogic => {
                let Some(profile_name) = self
                    .selected_profile_index
                    .and_then(|index| self.profiles.get(index))
                    .cloned()
                else {
                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-profile-selected-title"),
                        message: crate::tr!("admin-select-profile-add-logic"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose:
                            crate::ui::handlers::context::DialogPurpose::AdminAddTableNeedsProfile,
                    }));
                };

                let Some(table_index) = self.selected_table_index else {
                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-table-selected-title"),
                        message: crate::tr!("admin-select-table-add-logic"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                let Some(table) = self.current_tables.get(table_index).cloned() else {
                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-table-selected-title"),
                        message: crate::tr!("admin-table-unavailable"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                let Some(column_index) = self.selected_column_index else {
                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-column-selected-title"),
                        message: crate::tr!("admin-select-column-add-logic"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                let Some(target_column) = self.current_columns.get(column_index).cloned() else {
                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-column-selected-title"),
                        message: crate::tr!("admin-column-unavailable"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                Ok(crate::executor::handler::app(AppAction::OpenAddLogic {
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
                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-profile-selected-title"),
                        message: crate::tr!("admin-select-profile-add-validation"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose:
                            crate::ui::handlers::context::DialogPurpose::AdminAddTableNeedsProfile,
                    }));
                };

                let Some(table_index) = self.selected_table_index else {
                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-table-selected-title"),
                        message: crate::tr!("admin-select-table-add-validation"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                let Some(table) = self.current_tables.get(table_index).cloned() else {
                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-no-table-selected-title"),
                        message: crate::tr!("admin-table-unavailable"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: crate::ui::handlers::context::DialogPurpose::LoginFailed,
                    }));
                };

                Ok(crate::executor::handler::app(
                    AppAction::OpenAddValidation {
                        profile_name,
                        table_id: table.id,
                        table_name: table.name,
                        target_column: self
                            .selected_column_index
                            .and_then(|index| self.current_columns.get(index))
                            .cloned()
                            .unwrap_or_default(),
                    },
                ))
            }
            AdminButton::AddRule => Ok(crate::executor::handler::app(
                AppAction::OpenAddValidationSet {
                    profile_name: String::new(),
                },
            )),
            AdminButton::AddTable => {
                if let Some(profile_name) = self
                    .selected_profile_index
                    .and_then(|index| self.profiles.get(index))
                    .cloned()
                {
                    Ok(crate::executor::handler::app(AppAction::OpenAddTable {
                        profile_name,
                    }))
                } else {
                    Ok(crate::executor::handler::app(AppAction::OpenAddTable {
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
                Ok(crate::executor::handler::app(AppAction::OpenImport {
                    profile_name,
                    table_name: table_names.join(", "),
                }))
            }
            AdminButton::Export => Ok(match self.import_export_target() {
                Ok((profile_name, table_name)) => {
                    crate::executor::handler::app(AppAction::OpenExport {
                        profile_name,
                        table_name,
                    })
                }
                Err(dialog) => dialog,
            }),
            AdminButton::Logout => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::Intro),
            )),
        }
    }
}

#[cfg(test)]
include!("state_tests.rs");
