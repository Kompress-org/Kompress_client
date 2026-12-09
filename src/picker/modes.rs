// src/picker/modes.rs
//
// Client-owned picker mode payloads. These are domain concepts (admin objects,
// form rows, add-logic references) that the generic `tui_pages::picker` library
// stores opaquely as its mode parameter `M`. See [`ClientPickerMode`].

use super::PickerEntry;

/// The mode payload carried by the client's [`PickerData`](super::PickerData).
///
/// A picker with no mode (`None`) is a plain generic fuzzy picker; these
/// variants attach the extra per-page state the client needs to drive
/// async/staged pickers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientPickerMode {
    /// The keybinding reference. Carries no state — it marks the picker so
    /// activating a row is resolved against the action registry and never falls
    /// through to a page's own picker handling.
    Keybindings,
    /// Carry menu rows in the same order as the picker entries.
    Carry(Vec<crate::pages::forms::carry_picker::CarryMenuItem>),
    Healthcheck(crate::pages::healthcheck::Context),
    PostingTemplates(crate::pages::posting_templates::picker::ContextData),
    Accounting(crate::pages::accounting::state::AccountingPicker),
    AdminObjects(AdminObjectPickerState),
    FormRows(FormPickerState),
    AddLogicReferences(AddLogicPickerState),
    /// Library rows in the same order as the picker entries.
    AddValidationLibrary(
        Vec<crate::pages::add_validation::state::AddValidationLibraryEntry>,
    ),
    /// Library rows in the same order as the picker entries.
    AddValidationSetLibrary(
        Vec<crate::pages::add_validation_set::state::AddValidationSetLibraryEntry>,
    ),
    Documents(DocumentPickerState),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentPickerState {
    pub schema_id: Option<i64>,
    pub template_name: Option<String>,
}

impl DocumentPickerState {
    pub fn new(schema_id: Option<i64>, template_name: Option<String>) -> Self {
        Self {
            schema_id,
            template_name,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddLogicPickerState {
    pub current_column_entries: Vec<PickerEntry>,
    pub table_entries: Vec<PickerEntry>,
    pub linked_column_entries: Vec<PickerEntry>,
    pub selected_table: Option<String>,
    pub selected_column: Option<String>,
}

impl AddLogicPickerState {
    pub fn new(
        current_column_entries: Vec<PickerEntry>,
        table_entries: Vec<PickerEntry>,
        linked_column_entries: Vec<PickerEntry>,
    ) -> Self {
        Self {
            current_column_entries,
            table_entries,
            linked_column_entries,
            selected_table: None,
            selected_column: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminObjectPickerState {
    pub profile_name: String,
    pub table_entries: Vec<PickerEntry>,
    pub request_id: u64,
    pub last_dispatched_query: String,
    pub loading: bool,
    pub showing_rows: bool,
}

impl AdminObjectPickerState {
    pub fn new(profile_name: String, table_entries: Vec<PickerEntry>) -> Self {
        Self {
            profile_name,
            table_entries,
            request_id: 0,
            last_dispatched_query: String::new(),
            loading: false,
            showing_rows: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FormPickerSearchScope {
    #[default]
    CurrentTable,
    ProfileWide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormPickerState {
    pub path: String,
    pub profile_name: String,
    pub table_name: String,
    pub search_scope: FormPickerSearchScope,
    pub available_columns: Vec<String>,
    pub default_order_by: Option<String>,
    pub linked: Vec<common::proto::kompress::search::LinkedConstraint>,
    pub children: Vec<common::proto::kompress::search::ChildConstraint>,
    pub field_filters: Vec<(String, String, i32)>,
    pub last_dispatched_query: String,
    pub request_id: u64,
    pub loading: bool,
    pub loaded_count: usize,
    pub has_more_latest_rows: bool,
    pub has_more_search_rows: bool,
}

impl FormPickerState {
    pub fn new(
        path: String,
        profile_name: String,
        table_name: String,
        search_scope: FormPickerSearchScope,
        available_columns: Vec<String>,
        default_order_by: Option<String>,
    ) -> Self {
        Self {
            path,
            profile_name,
            table_name,
            search_scope,
            available_columns,
            default_order_by,
            field_filters: Vec::new(),
            linked: Vec::new(),
            children: Vec::new(),
            last_dispatched_query: String::new(),
            request_id: 0,
            loading: false,
            loaded_count: 0,
            has_more_latest_rows: false,
            has_more_search_rows: false,
        }
    }
}
