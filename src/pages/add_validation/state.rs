use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusIntent, FocusQuery, FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::pages::add_validation::data::{
    AddValidationState, ColumnValidationAssignment, ColumnValidationAssignmentSource,
};
use crate::pages::add_validation::logic::{
    build_rule_preview_data_for_assignment_rule, build_rule_preview_data_for_set_item,
};
use crate::picker::{PickerData, PickerEntry, PickerField, PickerScope, client_field_weights};
use crate::ui::handlers::context::DialogPurpose;
use common::proto::komp_ac::table_validation::FieldValidation;
use ratatui::widgets::ListState;
use tui_pages::canvas::{AppMode, FormEditor};
use tui_pages::define_buttons;

define_buttons!(AddValidationButton {
    Save,
    Remove,
    Cancel
});

pub const ADD_VALIDATION_COLUMNS_SECTION: usize = 0;
pub const ADD_VALIDATION_LIBRARY_SECTION: usize = 1;
pub const ADD_VALIDATION_PREVIEW_SECTION: usize = 2;
pub const ADD_VALIDATION_LIBRARY_PICKER_TITLE: &str = "validation assignment library";
const ADD_VALIDATION_LIBRARY_PICKER_KIND_FIELD: &str = "library_kind";
const ADD_VALIDATION_LIBRARY_PICKER_INDEX_FIELD: &str = "library_index";
const ADD_VALIDATION_LIBRARY_PICKER_SET_FIELD: &str = "library_set";
const ADD_VALIDATION_LIBRARY_PICKER_RULE_FIELD: &str = "library_rule";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddValidationLibraryEntryKind {
    ValidationSet,
    GlobalRule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddValidationLibraryEntry {
    pub kind: AddValidationLibraryEntryKind,
    pub index: usize,
}

impl AddValidationLibraryEntry {
    fn picker_kind_value(self) -> &'static str {
        match self.kind {
            AddValidationLibraryEntryKind::ValidationSet => "set",
            AddValidationLibraryEntryKind::GlobalRule => "rule",
        }
    }

    pub(crate) fn from_picker_entry(entry: &PickerEntry) -> Option<Self> {
        let kind = entry
            .fields
            .iter()
            .find(|field| field.key == ADD_VALIDATION_LIBRARY_PICKER_KIND_FIELD)
            .and_then(|field| match field.value.as_str() {
                "set" => Some(AddValidationLibraryEntryKind::ValidationSet),
                "rule" => Some(AddValidationLibraryEntryKind::GlobalRule),
                _ => None,
            })?;
        let index = entry
            .fields
            .iter()
            .find(|field| field.key == ADD_VALIDATION_LIBRARY_PICKER_INDEX_FIELD)
            .and_then(|field| field.value.parse::<usize>().ok())?;

        Some(Self { kind, index })
    }
}

pub fn is_add_validation_library_picker(picker: &PickerData) -> bool {
    picker.title.as_deref() == Some(ADD_VALIDATION_LIBRARY_PICKER_TITLE)
}

pub fn selected_library_entry_from_picker(
    picker: &PickerData,
) -> Option<AddValidationLibraryEntry> {
    if !is_add_validation_library_picker(picker) {
        return None;
    }

    AddValidationLibraryEntry::from_picker_entry(picker.selected_entry()?)
}

#[derive(Debug)]
pub struct AddValidationPageState {
    pub state: AddValidationState,
    pub editor: FormEditor<AddValidationState>,
    pub column_list_state: ListState,
    pub library_list_state: ListState,
    pub preview_rule_list_state: ListState,
}

impl crate::pages::widgets::PageCanvasWidgets for AddValidationPageState {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a crate::state::app::state::AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut crate::state::app::state::AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
    }
}

impl Default for AddValidationPageState {
    fn default() -> Self {
        let state = AddValidationState::default();
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            column_list_state: ListState::default(),
            library_list_state: ListState::default(),
            preview_rule_list_state: ListState::default(),
        }
    }
}

impl AddValidationPageState {
    pub fn new(
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    ) -> Self {
        let state = AddValidationState {
            profile_name,
            selected_table_id: Some(table_id),
            selected_table_name: Some(table_name),
            target_column,
            ..AddValidationState::default()
        };
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            column_list_state: ListState::default(),
            library_list_state: ListState::default(),
            preview_rule_list_state: ListState::default(),
        }
    }

    pub fn sync_from_editor(&mut self) {}

    pub fn sync_editor_from_state(&mut self) {}

    pub fn handle_key_event(
        &mut self,
        _key_event: crossterm::event::KeyEvent,
    ) -> tui_pages::canvas::KeyEventOutcome {
        tui_pages::canvas::KeyEventOutcome::NotMatched
    }

    pub fn mode(&self) -> AppMode {
        AppMode::Nor
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
    }

    pub fn selected_column_validation(&self) -> Option<&FieldValidation> {
        self.state
            .table_validations
            .iter()
            .find(|validation| validation.data_key == self.state.target_column)
    }

    pub fn selected_column_has_stored_validation(&self) -> bool {
        self.selected_column_validation().is_some()
    }

    pub fn stored_validation_label_for_column(&self, column: &str) -> Option<String> {
        let _ = self
            .state
            .table_validations
            .iter()
            .find(|validation| validation.data_key == column)?;

        self.stored_validation_library_entry_for_column(column)
            .and_then(|entry| self.library_entry_label(entry))
            .or_else(|| Some(crate::tr!("validation-stored-label")))
    }

    pub fn stored_validation_library_entry_for_column(
        &self,
        column: &str,
    ) -> Option<AddValidationLibraryEntry> {
        let validation = self
            .state
            .table_validations
            .iter()
            .find(|validation| validation.data_key == column)?;

        self.state
            .validation_sets
            .iter()
            .enumerate()
            .find_map(|(index, set)| {
                let resolved = set.resolved_validation.as_ref()?;
                validation_payload_matches(validation, resolved).then_some(
                    AddValidationLibraryEntry {
                        kind: AddValidationLibraryEntryKind::ValidationSet,
                        index,
                    },
                )
            })
            .or_else(|| {
                self.state
                    .validation_rules
                    .iter()
                    .enumerate()
                    .find_map(|(index, rule)| {
                        let rule_validation = rule.validation.as_ref()?;
                        validation_payload_matches(validation, rule_validation).then_some(
                            AddValidationLibraryEntry {
                                kind: AddValidationLibraryEntryKind::GlobalRule,
                                index,
                            },
                        )
                    })
            })
    }

    fn library_entry_label(&self, entry: AddValidationLibraryEntry) -> Option<String> {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => self
                .state
                .validation_sets
                .get(entry.index)
                .map(|set| crate::tr!("validation-source-set", "name" => set.name.clone())),
            AddValidationLibraryEntryKind::GlobalRule => self
                .state
                .validation_rules
                .get(entry.index)
                .map(|rule| crate::tr!("validation-source-rule", "name" => rule.name.clone())),
        }
    }

    pub fn selected_column_index(&self) -> Option<usize> {
        self.state
            .table_columns
            .iter()
            .position(|column| column == &self.state.target_column)
    }

    pub fn selected_column_assignment(&self) -> Option<&ColumnValidationAssignment> {
        let selected_column = self.state.target_column.as_str();
        self.state
            .column_assignments
            .iter()
            .find(|assignment| assignment.column == selected_column)
    }

    pub fn column_assignment(&self, column: &str) -> Option<&ColumnValidationAssignment> {
        self.state
            .column_assignments
            .iter()
            .find(|assignment| assignment.column == column)
    }

    pub fn set_table_context(
        &mut self,
        columns: Vec<String>,
        validations: Vec<FieldValidation>,
    ) -> Option<String> {
        self.state.table_column_types.clear();
        self.set_table_context_inner(columns, validations)
    }

    pub fn set_table_context_with_types(
        &mut self,
        columns: Vec<(String, String)>,
        validations: Vec<FieldValidation>,
    ) -> Option<String> {
        self.state.table_column_types = columns.iter().cloned().collect();
        self.set_table_context_inner(
            columns.into_iter().map(|(column, _)| column).collect(),
            validations,
        )
    }

    fn set_table_context_inner(
        &mut self,
        columns: Vec<String>,
        validations: Vec<FieldValidation>,
    ) -> Option<String> {
        self.state.loaded_table_context_id = self.state.selected_table_id;
        let previous_assignments = std::mem::take(&mut self.state.column_assignments);
        self.state.table_columns = columns;
        self.state.table_validations = validations;
        self.state.column_assignments = self
            .state
            .table_columns
            .iter()
            .map(|column| {
                previous_assignments
                    .iter()
                    .find(|assignment| assignment.column == *column)
                    .cloned()
                    .unwrap_or_else(|| ColumnValidationAssignment {
                        column: column.clone(),
                        pending_source: None,
                        dirty: false,
                    })
            })
            .collect();

        if !self.state.target_column.trim().is_empty()
            && !self
                .state
                .table_columns
                .iter()
                .any(|column| column == &self.state.target_column)
        {
            self.state.target_column.clear();
        }

        self.column_list_state.select(self.selected_column_index());
        None
    }

    pub fn mark_assignments_saved(&mut self) {
        if let Some(removed_column) = self.state.pending_validation_removal.take() {
            self.state
                .table_validations
                .retain(|validation| validation.data_key != removed_column);
            if let Some(assignment) = self
                .state
                .column_assignments
                .iter_mut()
                .find(|assignment| assignment.column == removed_column)
            {
                assignment.pending_source = None;
                assignment.dirty = false;
            }
        }

        let saved_validations = self
            .state
            .column_assignments
            .iter()
            .filter(|assignment| assignment.dirty)
            .filter_map(|assignment| {
                let source = assignment.pending_source.as_ref()?;
                self.validation_for_assignment_source(&assignment.column, source)
            })
            .collect::<Vec<_>>();

        for validation in saved_validations {
            if let Some(existing) = self
                .state
                .table_validations
                .iter_mut()
                .find(|existing| existing.data_key == validation.data_key)
            {
                *existing = validation;
            } else {
                self.state.table_validations.push(validation);
            }
        }

        for assignment in &mut self.state.column_assignments {
            if assignment.dirty {
                assignment.pending_source = None;
                assignment.dirty = false;
            }
        }
    }

    fn validation_for_assignment_source(
        &self,
        column: &str,
        source: &ColumnValidationAssignmentSource,
    ) -> Option<FieldValidation> {
        let mut validation = match source {
            ColumnValidationAssignmentSource::ValidationSet { name, index } => self
                .state
                .validation_sets
                .get(*index)
                .filter(|set| set.name == *name)
                .and_then(|set| set.resolved_validation.clone()),
            ColumnValidationAssignmentSource::GlobalRule { name, index } => self
                .state
                .validation_rules
                .get(*index)
                .filter(|rule| rule.name == *name)
                .and_then(|rule| rule.validation.clone()),
        }?;
        validation.data_key = column.to_string();
        Some(validation)
    }

    pub fn needs_table_context_fetch(&self) -> bool {
        let Some(table_id) = self.state.selected_table_id else {
            return false;
        };

        self.state.loaded_table_context_id != Some(table_id)
    }

    fn focus_column(&mut self, index: usize) -> Option<String> {
        let Some(column) = self.state.table_columns.get(index).cloned() else {
            return None;
        };

        if self.state.target_column == column {
            self.column_list_state.select(Some(index));
            return None;
        }

        self.state.target_column = column;
        self.column_list_state.select(Some(index));
        if let Some(entry) = self.applied_library_entry() {
            self.library_list_state
                .select(self.library_entry_position(entry));
            self.sync_selected_assignment_fields(entry);
            self.normalize_preview_rule_selection();
        } else {
            self.state.selected_set_index = None;
            self.state.selected_rule_index = None;
            self.library_list_state.select(None);
            self.preview_rule_list_state.select(None);
        }
        None
    }

    pub fn select_column(&mut self, index: usize) -> Option<String> {
        self.focus_column(index)
    }

    pub fn deselect_column(&mut self) {
        self.state.target_column.clear();
        self.state.selected_set_index = None;
        self.state.selected_rule_index = None;
        self.column_list_state.select(None);
        self.library_list_state.select(None);
        self.preview_rule_list_state.select(None);
    }

    pub fn clear_selected_column_pending_assignment(&mut self) -> bool {
        let selected_column = self.state.target_column.as_str();
        if selected_column.trim().is_empty() {
            return false;
        }

        let Some(assignment) = self
            .state
            .column_assignments
            .iter_mut()
            .find(|assignment| assignment.column == selected_column && assignment.dirty)
        else {
            return false;
        };

        assignment.pending_source = None;
        assignment.dirty = false;
        self.state.selected_set_index = None;
        self.state.selected_rule_index = None;
        self.library_list_state.select(None);
        self.preview_rule_list_state.select(None);
        self.state.has_unsaved_changes = self
            .state
            .column_assignments
            .iter()
            .any(|assignment| assignment.dirty);
        true
    }

    pub fn sync_from_focus_query(&mut self, focus_query: &FocusQuery) {
        let Some(FocusTarget::SectionItem { section, item }) = &focus_query.current else {
            return;
        };

        match *section {
            ADD_VALIDATION_COLUMNS_SECTION => {
                if *item >= self.state.table_columns.len() {
                    self.column_list_state.select(None);
                    return;
                }

                self.column_list_state.select(Some(*item));
            }
            ADD_VALIDATION_LIBRARY_SECTION => {
                if *item < self.library_item_count() {
                    self.library_list_state.select(Some(*item));
                }
            }
            ADD_VALIDATION_PREVIEW_SECTION => {
                if *item < self.selected_preview_rule_item_count() {
                    self.preview_rule_list_state.select(Some(*item));
                }
            }
            _ => {}
        }
    }

    pub fn set_assignment_options_loaded(&mut self) {
        if self.library_item_count() == 0 {
            self.library_list_state.select(None);
            self.preview_rule_list_state.select(None);
            return;
        }

        if let Some(entry) = self.applied_library_entry() {
            self.library_list_state
                .select(self.library_entry_position(entry));
            self.sync_selected_assignment_fields(entry);
            self.normalize_preview_rule_selection();
        }
    }

    pub fn library_entries(&self) -> Vec<AddValidationLibraryEntry> {
        let mut entries = Vec::with_capacity(
            self.state.validation_sets.len() + self.state.validation_rules.len(),
        );
        entries.extend(
            self.state
                .validation_sets
                .iter()
                .enumerate()
                .map(|(index, _)| AddValidationLibraryEntry {
                    kind: AddValidationLibraryEntryKind::ValidationSet,
                    index,
                }),
        );
        entries.extend(
            self.state
                .validation_rules
                .iter()
                .enumerate()
                .map(|(index, _)| AddValidationLibraryEntry {
                    kind: AddValidationLibraryEntryKind::GlobalRule,
                    index,
                }),
        );
        if self.selected_column_uses_automatic_jiff_input() {
            entries.retain(|entry| !self.library_entry_contains_mask(*entry));
        }
        entries
    }

    pub fn library_item_count(&self) -> usize {
        self.library_entries().len()
    }

    pub fn library_entry_position(&self, entry: AddValidationLibraryEntry) -> Option<usize> {
        self.library_entries()
            .iter()
            .position(|candidate| *candidate == entry)
    }

    fn assignment_source_for_entry(
        &self,
        entry: AddValidationLibraryEntry,
    ) -> Option<ColumnValidationAssignmentSource> {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => {
                let set = self.state.validation_sets.get(entry.index)?;
                Some(ColumnValidationAssignmentSource::ValidationSet {
                    name: set.name.clone(),
                    index: entry.index,
                })
            }
            AddValidationLibraryEntryKind::GlobalRule => {
                let rule = self.state.validation_rules.get(entry.index)?;
                Some(ColumnValidationAssignmentSource::GlobalRule {
                    name: rule.name.clone(),
                    index: entry.index,
                })
            }
        }
    }

    fn library_entry_for_assignment_source(
        &self,
        source: &ColumnValidationAssignmentSource,
    ) -> Option<AddValidationLibraryEntry> {
        match source {
            ColumnValidationAssignmentSource::ValidationSet { name, index } => self
                .state
                .validation_sets
                .get(*index)
                .filter(|set| set.name == *name)
                .map(|_| AddValidationLibraryEntry {
                    kind: AddValidationLibraryEntryKind::ValidationSet,
                    index: *index,
                }),
            ColumnValidationAssignmentSource::GlobalRule { name, index } => self
                .state
                .validation_rules
                .get(*index)
                .filter(|rule| rule.name == *name)
                .map(|_| AddValidationLibraryEntry {
                    kind: AddValidationLibraryEntryKind::GlobalRule,
                    index: *index,
                }),
        }
    }

    fn sync_selected_assignment_fields(&mut self, entry: AddValidationLibraryEntry) {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => {
                self.state.selected_set_index = Some(entry.index);
                self.state.selected_rule_index = None;
                self.state.use_set_assignment = true;
            }
            AddValidationLibraryEntryKind::GlobalRule => {
                self.state.selected_rule_index = Some(entry.index);
                self.state.selected_set_index = None;
                self.state.use_set_assignment = false;
            }
        }
    }

    pub fn apply_library_entry(&mut self, entry: AddValidationLibraryEntry) -> bool {
        if self.selected_column_has_stored_validation() {
            return false;
        }
        if self.selected_column_uses_automatic_jiff_input()
            && self.library_entry_contains_mask(entry)
        {
            return false;
        }

        self.library_list_state
            .select(self.library_entry_position(entry));
        let Some(source) = self.assignment_source_for_entry(entry) else {
            return false;
        };
        let Some(column) = self
            .selected_column_index()
            .and_then(|index| self.state.table_columns.get(index))
            .cloned()
            .or_else(|| {
                (!self.state.target_column.trim().is_empty())
                    .then(|| self.state.target_column.clone())
            })
        else {
            return false;
        };

        if let Some(assignment) = self
            .state
            .column_assignments
            .iter_mut()
            .find(|assignment| assignment.column == column)
        {
            assignment.pending_source = Some(source);
            assignment.dirty = true;
        } else {
            self.state
                .column_assignments
                .push(ColumnValidationAssignment {
                    column,
                    pending_source: Some(source),
                    dirty: true,
                });
        }

        self.sync_selected_assignment_fields(entry);
        self.state.has_unsaved_changes = true;
        self.normalize_preview_rule_selection();
        true
    }

    fn selected_column_uses_automatic_jiff_input(&self) -> bool {
        self.state
            .table_column_types
            .get(&self.state.target_column)
            .is_some_and(|field_type| {
                tui_pages::canvas::JiffFieldType::is_automatic_logical_type_with_authenticated_user_timezone(
                    field_type,
                )
            })
    }

    fn library_entry_contains_mask(&self, entry: AddValidationLibraryEntry) -> bool {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => self
                .state
                .validation_sets
                .get(entry.index)
                .and_then(|set| set.resolved_validation.as_ref()),
            AddValidationLibraryEntryKind::GlobalRule => self
                .state
                .validation_rules
                .get(entry.index)
                .and_then(|rule| rule.validation.as_ref()),
        }
        .and_then(|validation| validation.mask.as_ref())
        .is_some()
    }

    pub fn apply_library_entry_by_position(&mut self, position: usize) -> bool {
        let Some(entry) = self.library_entries().get(position).copied() else {
            return false;
        };

        self.apply_library_entry(entry)
    }

    pub fn focus_library_entry(&mut self, entry: AddValidationLibraryEntry) -> Option<usize> {
        let position = self.library_entry_position(entry)?;
        self.library_list_state.select(Some(position));
        self.normalize_preview_rule_selection();
        Some(position)
    }

    fn normalize_preview_rule_selection(&mut self) {
        let item_count = self.selected_preview_rule_item_count();
        if item_count == 0 {
            self.preview_rule_list_state.select(None);
            return;
        }

        let selected = self
            .preview_rule_list_state
            .selected()
            .map(|index| index.min(item_count - 1))
            .or(Some(0));
        self.preview_rule_list_state.select(selected);
    }

    pub fn selected_preview_rule_item_count(&self) -> usize {
        let Some(entry) = self.selected_library_entry() else {
            return 0;
        };

        if !matches!(entry.kind, AddValidationLibraryEntryKind::ValidationSet) {
            return 0;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.rule_items.len())
            .unwrap_or(0)
    }

    pub fn selected_preview_rule_items(
        &self,
    ) -> Option<&[common::proto::komp_ac::table_validation::ValidationSetRuleItem]> {
        let entry = self.selected_library_entry()?;
        self.rule_items_for_library_entry(entry)
    }

    pub fn rule_items_for_library_entry(
        &self,
        entry: AddValidationLibraryEntry,
    ) -> Option<&[common::proto::komp_ac::table_validation::ValidationSetRuleItem]> {
        if !matches!(entry.kind, AddValidationLibraryEntryKind::ValidationSet) {
            return None;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.rule_items.as_slice())
    }

    pub fn selected_library_entry(&self) -> Option<AddValidationLibraryEntry> {
        self.focused_library_entry()
            .or_else(|| self.applied_library_entry())
    }

    pub fn focused_library_entry(&self) -> Option<AddValidationLibraryEntry> {
        let index = self.library_list_state.selected()?;
        self.library_entries().get(index).copied()
    }

    pub fn applied_library_entry(&self) -> Option<AddValidationLibraryEntry> {
        self.selected_column_assignment()
            .and_then(|assignment| assignment.pending_source.as_ref())
            .and_then(|source| self.library_entry_for_assignment_source(source))
    }

    pub fn existing_selection_preview_data(
        &self,
    ) -> anyhow::Result<Option<crate::pages::add_validation::logic::AssignmentRulePreviewData>>
    {
        let Some(entry) = self.selected_library_entry() else {
            return Ok(None);
        };

        self.preview_data_for_library_entry(entry)
    }

    pub fn preview_data_for_library_entry(
        &self,
        entry: AddValidationLibraryEntry,
    ) -> anyhow::Result<Option<crate::pages::add_validation::logic::AssignmentRulePreviewData>>
    {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => {
                let Some(set) = self.state.validation_sets.get(entry.index) else {
                    return Ok(None);
                };
                let Some(index) = self
                    .preview_rule_list_state
                    .selected()
                    .filter(|index| *index < set.rule_items.len())
                    .or_else(|| (!set.rule_items.is_empty()).then_some(0))
                else {
                    return Ok(None);
                };
                build_rule_preview_data_for_set_item(&self.state, &set.rule_items[index]).map(Some)
            }
            AddValidationLibraryEntryKind::GlobalRule => {
                let Some(rule) = self.state.validation_rules.get(entry.index) else {
                    return Ok(None);
                };
                build_rule_preview_data_for_assignment_rule(&self.state.profile_name, rule)
                    .map(Some)
            }
        }
    }

    pub fn build_library_picker(&self) -> PickerData {
        let mut picker = PickerData::with_entries(self.library_picker_entries())
            .with_field_weights(client_field_weights());
        picker.title = Some(ADD_VALIDATION_LIBRARY_PICKER_TITLE.to_string());
        picker.query_placeholder = crate::tr!("picker-search-sets-and-rules");
        picker.empty_preview = crate::tr!("picker-no-sets-or-rules");
        picker.set_scopes(self.library_picker_scopes());
        picker
    }

    pub fn sync_library_picker(&self, picker: &mut PickerData) {
        picker.title = Some(ADD_VALIDATION_LIBRARY_PICKER_TITLE.to_string());
        picker.query_placeholder = crate::tr!("picker-search-sets-and-rules");
        picker.empty_preview = crate::tr!("picker-no-sets-or-rules");
        picker.set_scopes(self.library_picker_scopes());
        picker.set_entries(self.library_picker_entries());
    }

    fn library_picker_scopes(&self) -> Vec<PickerScope> {
        vec![
            PickerScope::new(
                "set",
                crate::tr!("validation-set-scope-validation-set"),
                vec![ADD_VALIDATION_LIBRARY_PICKER_SET_FIELD.to_string()],
            )
            .with_aliases(["sets"])
            .with_completion_key(ADD_VALIDATION_LIBRARY_PICKER_SET_FIELD),
            PickerScope::new(
                "rule",
                crate::tr!("validation-set-scope-global-rule"),
                vec![ADD_VALIDATION_LIBRARY_PICKER_RULE_FIELD.to_string()],
            )
            .with_aliases(["rules"])
            .with_completion_key(ADD_VALIDATION_LIBRARY_PICKER_RULE_FIELD),
        ]
    }

    fn library_picker_entries(&self) -> Vec<PickerEntry> {
        self.library_entries()
            .into_iter()
            .filter_map(|entry| self.library_entry_picker_entry(entry))
            .collect()
    }

    fn library_entry_picker_entry(&self, entry: AddValidationLibraryEntry) -> Option<PickerEntry> {
        match entry.kind {
            AddValidationLibraryEntryKind::ValidationSet => {
                let set = self.state.validation_sets.get(entry.index)?;
                let description = set.description.clone().unwrap_or_default();
                Some(
                    PickerEntry::new(
                        set.name.clone(),
                        vec![
                            crate::tr!("validation-set-kind-set"),
                            crate::tr!("validation-set-rule-count", "count" => set.rule_items.len() as i64),
                            if description.trim().is_empty() {
                                crate::tr!("validation-set-no-description")
                            } else {
                                description.clone()
                            },
                        ],
                    )
                    .with_fields(vec![
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_KIND_FIELD,
                            entry.picker_kind_value(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_INDEX_FIELD,
                            entry.index.to_string(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_SET_FIELD,
                            format!("{} {} {}", set.name, set.rule_items.len(), description),
                        ),
                        PickerField::new("kind_label", "set"),
                        PickerField::new(
                            "details",
                            crate::tr!("validation-set-rule-count", "count" => set.rule_items.len() as i64),
                        ),
                        PickerField::new("description", description),
                    ]),
                )
            }
            AddValidationLibraryEntryKind::GlobalRule => {
                let rule = self.state.validation_rules.get(entry.index)?;
                let raw_description = rule.description.clone().unwrap_or_default();
                let description = if raw_description.trim().is_empty() {
                    crate::tr!("validation-set-no-description")
                } else {
                    raw_description.clone()
                };
                Some(
                    PickerEntry::new(
                        rule.name.clone(),
                        vec![
                            crate::tr!("validation-set-kind-global-rule"),
                            description.clone(),
                        ],
                    )
                    .with_fields(vec![
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_KIND_FIELD,
                            entry.picker_kind_value(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_INDEX_FIELD,
                            entry.index.to_string(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_LIBRARY_PICKER_RULE_FIELD,
                            format!("{} {}", rule.name, raw_description),
                        ),
                        PickerField::new("kind_label", "rule"),
                        PickerField::new("description", description),
                    ]),
                )
            }
        }
    }

    fn validate_for_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        if self.state.selected_table_id.is_none() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: crate::tr!("error-cannot-save-no-target-table"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if let Err(error) =
            crate::pages::add_validation::logic::SaveValidationDraft::try_from(&self.state)
        {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: error.to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidation {
            draft: self.state.clone(),
        }))
    }

    fn remove_selected_validation(&mut self) -> anyhow::Result<Option<AppAction>> {
        if self.state.selected_table_id.is_none() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-remove-error-title"),
                message: crate::tr!("error-cannot-remove-no-target-table"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.clear_selected_column_pending_assignment() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-assignment-removed-title"),
                message: crate::tr!("dialog-assignment-removed-message"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.selected_column_validation().is_none() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-remove-error-title"),
                message: crate::tr!("error-no-stored-validation-to-remove"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self
            .state
            .column_assignments
            .iter()
            .any(|assignment| assignment.dirty)
        {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-remove-error-title"),
                message: crate::tr!("error-save-cancel-pending-before-remove"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        self.state.pending_validation_removal = Some(self.state.target_column.clone());
        self.state.has_unsaved_changes = true;

        if let Err(error) =
            crate::pages::add_validation::logic::SaveValidationDraft::try_from(&self.state)
        {
            self.state.pending_validation_removal = None;
            self.state.has_unsaved_changes = false;
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-remove-error-title"),
                message: error.to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidation {
            draft: self.state.clone(),
        }))
    }
}

fn validation_payload_matches(stored: &FieldValidation, library: &FieldValidation) -> bool {
    let mut stored = stored.clone();
    let mut library = library.clone();
    stored.data_key.clear();
    library.data_key.clear();
    stored == library
}

impl ActionHandler for AddValidationPageState {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        match action {
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                crate::interaction::action::KeybindActionCommand::PickerToggle,
            )) => Ok(PageActionResult::app(
                AppAction::ToggleAddValidationLibrarySearch,
            )),
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.validate_for_save().map(Into::into)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(PageActionResult::app(AppAction::CloseCurrentBuffer))
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Exit) => {
                if matches!(
                    focus,
                    FocusTarget::SectionItem {
                        section: ADD_VALIDATION_COLUMNS_SECTION,
                        ..
                    }
                ) {
                    self.deselect_column();
                    return Ok(PageActionResult::focus(FocusIntent::LeaveSection));
                }

                Ok(PageActionResult::none())
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                } else if matches!(focus, FocusTarget::Picker) {
                    return Ok(PageActionResult::app(
                        AppAction::SelectAddValidationLibrarySearchResult,
                    ));
                } else if let FocusTarget::Section(section) = focus {
                    let item_count = match *section {
                        ADD_VALIDATION_COLUMNS_SECTION => self.state.table_columns.len(),
                        ADD_VALIDATION_LIBRARY_SECTION => self.library_item_count(),
                        ADD_VALIDATION_PREVIEW_SECTION => self.selected_preview_rule_item_count(),
                        _ => 0,
                    };
                    if item_count > 0 {
                        if *section == ADD_VALIDATION_COLUMNS_SECTION {
                            return Ok(PageActionResult::focus(
                                crate::focus_manager::register_page_and_enter_section(
                                    self.focus_targets(),
                                    *section,
                                    item_count,
                                    self.selected_column_index().unwrap_or(0),
                                ),
                            ));
                        }
                        return Ok(PageActionResult::focus(FocusIntent::EnterSection {
                            item_count,
                        }));
                    }
                } else if let FocusTarget::SectionItem { section, item } = focus {
                    match *section {
                        ADD_VALIDATION_COLUMNS_SECTION => {
                            let _ = self.select_column(*item);
                        }
                        ADD_VALIDATION_LIBRARY_SECTION => {
                            if *item < self.library_item_count() {
                                if !self.apply_library_entry_by_position(*item)
                                    && self.selected_column_has_stored_validation()
                                {
                                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                                        title: crate::tr!("dialog-stored-validation-title"),
                                        message: crate::tr!("status-remove-stored-first"),
                                        buttons: vec![crate::tr!("common-ok")],
                                        purpose: DialogPurpose::LoginFailed,
                                    }));
                                }
                            }
                        }
                        ADD_VALIDATION_PREVIEW_SECTION => {
                            if *item < self.selected_preview_rule_item_count() {
                                self.preview_rule_list_state.select(Some(*item));
                            }
                        }
                        _ => {}
                    }
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::unhandled()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddValidationButton::from_index(index) else {
            return Ok(PageActionResult::unhandled());
        };

        match button {
            AddValidationButton::Save => self.validate_for_save().map(Into::into),
            AddValidationButton::Remove => self.remove_selected_validation().map(Into::into),
            AddValidationButton::Cancel => Ok(PageActionResult::app(AppAction::CloseCurrentBuffer)),
        }
    }
}

impl Focusable for AddValidationPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(ADD_VALIDATION_COLUMNS_SECTION)
            .section(ADD_VALIDATION_LIBRARY_SECTION)
            .section(ADD_VALIDATION_PREVIEW_SECTION)
            .button(AddValidationButton::Save.index())
            .button(AddValidationButton::Remove.index())
            .button(AddValidationButton::Cancel.index())
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::table_validation::{
        FieldValidation, ValidationRuleDefinition, ValidationSetDefinition, ValidationSetRuleItem,
        validation_set_rule_item,
    };

    fn sample_rule(name: &str) -> ValidationRuleDefinition {
        ValidationRuleDefinition {
            id: None,
            name: name.to_string(),
            description: None,
            validation: Some(FieldValidation {
                data_key: String::new(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
            }),
        }
    }

    #[test]
    fn assignment_options_do_not_default_to_first_library_entry() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.state.validation_sets = vec![ValidationSetDefinition {
            name: "set-a".to_string(),
            description: None,
            rule_items: vec![ValidationSetRuleItem {
                position: 0,
                name: Some("rule-a".to_string()),
                description: None,
                source: Some(validation_set_rule_item::Source::GlobalRuleName(
                    "rule-a".to_string(),
                )),
            }],
            resolved_validation: None,
        }];
        page.state.validation_rules = vec![sample_rule("rule-a")];

        page.set_assignment_options_loaded();

        assert_eq!(page.applied_library_entry(), None);
        assert_eq!(page.library_list_state.selected(), None);
        assert_eq!(page.preview_rule_list_state.selected(), None);
    }

    #[test]
    fn focus_moving_library_item_does_not_apply_it() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.state.validation_sets = vec![ValidationSetDefinition {
            name: "set-a".to_string(),
            description: None,
            rule_items: vec![ValidationSetRuleItem {
                position: 0,
                name: Some("rule-a".to_string()),
                description: None,
                source: Some(validation_set_rule_item::Source::GlobalRuleName(
                    "rule-a".to_string(),
                )),
            }],
            resolved_validation: None,
        }];
        page.state.validation_rules = vec![sample_rule("rule-a")];
        page.sync_from_focus_query(&FocusQuery {
            current: Some(FocusTarget::SectionItem {
                section: ADD_VALIDATION_LIBRARY_SECTION,
                item: 0,
            }),
        });

        assert_eq!(
            page.focused_library_entry(),
            Some(AddValidationLibraryEntry {
                kind: AddValidationLibraryEntryKind::ValidationSet,
                index: 0,
            })
        );
        assert_eq!(page.applied_library_entry(), None);
    }

    #[test]
    fn library_selection_creates_column_scoped_assignments() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            String::new(),
        );
        page.set_table_context(vec!["first".to_string(), "second".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a"), sample_rule("rule-b")];

        let _ = page.select_column(0);
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));
        let _ = page.select_column(1);
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 1,
        }));

        assert_eq!(
            page.state
                .column_assignments
                .iter()
                .filter(|assignment| assignment.dirty)
                .count(),
            2
        );

        let _ = page.select_column(0);
        assert_eq!(
            page.applied_library_entry(),
            Some(AddValidationLibraryEntry {
                kind: AddValidationLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );

        let draft = crate::pages::add_validation::logic::SaveValidationDraft::try_from(&page.state)
            .expect("dirty assignments should build a save draft");
        let assignment_count = match draft {
            crate::pages::add_validation::logic::SaveValidationDraft::Assignments {
                assignments,
                ..
            } => assignments.len(),
            crate::pages::add_validation::logic::SaveValidationDraft::RemoveStored { .. } => {
                panic!("expected assignment draft")
            }
        };
        assert_eq!(assignment_count, 2);
    }

    #[test]
    fn focusing_column_row_moves_cursor_without_changing_assignment_target() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            String::new(),
        );
        page.set_table_context(vec!["first".to_string(), "second".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a")];

        page.sync_from_focus_query(&FocusQuery {
            current: Some(FocusTarget::SectionItem {
                section: ADD_VALIDATION_COLUMNS_SECTION,
                item: 1,
            }),
        });

        assert!(page.state.target_column.is_empty());
        assert_eq!(page.column_list_state.selected(), Some(1));
        assert!(!page.state.has_unsaved_changes);

        let _ = page.select_column(1);
        assert_eq!(page.state.target_column, "second");

        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));
        assert_eq!(
            page.selected_column_assignment()
                .map(|assignment| assignment.column.as_str()),
            Some("second")
        );
    }

    #[test]
    fn global_rule_selection_keeps_preview_section_focusable() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.state.validation_rules = vec![sample_rule("rule-a")];
        page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        });

        assert_eq!(page.selected_preview_rule_item_count(), 0);
        assert!(
            page.focus_targets()
                .contains(&FocusTarget::Section(ADD_VALIDATION_PREVIEW_SECTION))
        );
    }

    #[test]
    fn stored_validation_blocks_new_assignment() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(
            vec!["column".to_string()],
            vec![FieldValidation {
                data_key: "column".to_string(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
            }],
        );
        page.state.validation_rules = vec![sample_rule("rule-a")];

        assert!(!page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));
        assert_eq!(page.applied_library_entry(), None);
    }

    #[test]
    fn remove_draft_excludes_selected_stored_validation() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "first".to_string(),
        );
        page.set_table_context(
            vec!["first".to_string(), "second".to_string()],
            vec![
                FieldValidation {
                    data_key: "first".to_string(),
                    limits: None,
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: true,
                    locked: false,
                },
                FieldValidation {
                    data_key: "second".to_string(),
                    limits: None,
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: true,
                    locked: false,
                },
            ],
        );
        page.state.pending_validation_removal = Some("first".to_string());

        let draft = crate::pages::add_validation::logic::SaveValidationDraft::try_from(&page.state)
            .expect("stored validation removal should build a save draft");

        match draft {
            crate::pages::add_validation::logic::SaveValidationDraft::RemoveStored {
                target_column,
                remaining_validations,
                ..
            } => {
                assert_eq!(target_column, "first");
                assert_eq!(remaining_validations.len(), 1);
                assert_eq!(remaining_validations[0].data_key, "second");
            }
            _ => panic!("expected remove draft"),
        }
    }

    #[test]
    fn stored_validation_label_matches_library_rule_payload() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(
            vec!["column".to_string()],
            vec![FieldValidation {
                data_key: "column".to_string(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
            }],
        );
        page.state.validation_rules = vec![sample_rule("rule-a")];

        assert_eq!(
            page.stored_validation_label_for_column("column").as_deref(),
            Some("RULE rule-a")
        );
    }

    #[test]
    fn stored_validation_label_matches_library_set_payload() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(
            vec!["column".to_string()],
            vec![FieldValidation {
                data_key: "column".to_string(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
            }],
        );
        page.state.validation_sets = vec![ValidationSetDefinition {
            name: "set-a".to_string(),
            description: None,
            rule_items: Vec::new(),
            resolved_validation: Some(FieldValidation {
                data_key: String::new(),
                limits: None,
                pattern: None,
                allowed_values: None,
                external_validation_enabled: false,
                mask: None,
                required: true,
                locked: false,
            }),
        }];

        assert_eq!(
            page.stored_validation_label_for_column("column").as_deref(),
            Some("SET set-a")
        );
    }

    #[test]
    fn deselect_column_clears_column_scoped_preview_state() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(vec!["column".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a")];
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));

        page.deselect_column();

        assert!(page.state.target_column.is_empty());
        assert_eq!(page.state.selected_rule_index, None);
        assert_eq!(page.state.selected_set_index, None);
        assert_eq!(page.column_list_state.selected(), None);
        assert_eq!(page.library_list_state.selected(), None);
        assert_eq!(page.preview_rule_list_state.selected(), None);
    }

    #[test]
    fn saved_assignments_become_stored_validations_locally() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            String::new(),
        );
        page.set_table_context(vec!["first".to_string(), "second".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a")];

        let _ = page.select_column(0);
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));
        let _ = page.select_column(1);
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));

        page.mark_assignments_saved();

        assert_eq!(page.state.table_validations.len(), 2);
        assert!(
            page.state
                .table_validations
                .iter()
                .any(|validation| validation.data_key == "first")
        );
        assert!(
            page.state
                .table_validations
                .iter()
                .any(|validation| validation.data_key == "second")
        );
        assert!(
            page.state
                .column_assignments
                .iter()
                .all(|assignment| { !assignment.dirty && assignment.pending_source.is_none() })
        );
    }

    #[test]
    fn remove_can_clear_unsaved_assignment_for_selected_column() {
        let mut page = AddValidationPageState::new(
            "profile".to_string(),
            1,
            "table".to_string(),
            "column".to_string(),
        );
        page.set_table_context(vec!["column".to_string()], Vec::new());
        page.state.validation_rules = vec![sample_rule("rule-a")];
        assert!(page.apply_library_entry(AddValidationLibraryEntry {
            kind: AddValidationLibraryEntryKind::GlobalRule,
            index: 0,
        }));

        assert!(page.clear_selected_column_pending_assignment());

        let assignment = page
            .state
            .column_assignments
            .iter()
            .find(|assignment| assignment.column == "column")
            .expect("assignment should remain tracked");
        assert!(!assignment.dirty);
        assert!(assignment.pending_source.is_none());
        assert!(!page.state.has_unsaved_changes);
        assert_eq!(page.applied_library_entry(), None);
    }
}
