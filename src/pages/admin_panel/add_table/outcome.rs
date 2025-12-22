// src/pages/admin_panel/add_table/outcome.rs

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddTableOutcome {
    FocusChanged(String),
    AddColumn,
    SaveTable,
    DeleteSelected,
    Cancel,
    None,
}
