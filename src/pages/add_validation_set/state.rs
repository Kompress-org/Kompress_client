use crate::dialog::state::DialogData;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusIntent, FocusQuery, FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::pages::add_validation_set::data::{
    AddValidationSetDeleteTarget, AddValidationSetState, private_rule_key,
};
use crate::pages::add_validation_set::logic::{
    RuleItemPreviewData, SaveValidationSetDraft, build_rule_item_preview_data,
    format_rule_item_preview_text, format_set_preview_text, validate_rule_items_for_save,
};
use crate::picker::{PickerData, PickerEntry, PickerField, PickerScope, client_field_weights};
use crate::ui::handlers::context::DialogPurpose;
use ratatui::widgets::ListState;
use std::collections::BTreeSet;
use tui_pages::canvas::{AppMode, CanvasAction, DataProvider, FormEditor};
use tui_pages::define_buttons;

define_buttons!(AddValidationSetButton {
    NewSet,
    SaveSet,
    AddGlobalRule,
    PrivateRule,
    GlobalRule,
    Remove,
    Cancel
});

pub const ADD_VALIDATION_SET_SETS_SECTION: usize = 0;
pub const ADD_VALIDATION_SET_PREVIEW_SECTION: usize = 1;
pub const ADD_VALIDATION_SET_LIBRARY_PICKER_TITLE: &str = "validation set library";
const ADD_VALIDATION_SET_LIBRARY_PICKER_KIND_FIELD: &str = "library_kind";
const ADD_VALIDATION_SET_LIBRARY_PICKER_INDEX_FIELD: &str = "library_index";
const ADD_VALIDATION_SET_LIBRARY_PICKER_SET_FIELD: &str = "library_set";
const ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD: &str = "library_rule";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddValidationSetLibraryEntryKind {
    ValidationSet,
    GlobalRule,
}

impl Ord for AddValidationSetLibraryEntryKind {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use AddValidationSetLibraryEntryKind::*;
        match (self, other) {
            (ValidationSet, ValidationSet) | (GlobalRule, GlobalRule) => std::cmp::Ordering::Equal,
            (ValidationSet, GlobalRule) => std::cmp::Ordering::Less,
            (GlobalRule, ValidationSet) => std::cmp::Ordering::Greater,
        }
    }
}

impl PartialOrd for AddValidationSetLibraryEntryKind {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddValidationSetLibraryEntry {
    pub kind: AddValidationSetLibraryEntryKind,
    pub index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddValidationSetDraftRuleEntry {
    PrivateRule { rule_item_index: usize },
    GlobalRule(AddValidationSetLibraryEntry),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AddValidationSetLibrarySelection {
    pub kind: AddValidationSetLibraryEntryKind,
    pub name: String,
}

impl AddValidationSetLibraryEntry {
    fn picker_kind_value(self) -> &'static str {
        match self.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => "set",
            AddValidationSetLibraryEntryKind::GlobalRule => "rule",
        }
    }

    fn from_picker_entry(entry: &PickerEntry) -> Option<Self> {
        let kind = entry
            .fields
            .iter()
            .find(|field| field.key == ADD_VALIDATION_SET_LIBRARY_PICKER_KIND_FIELD)
            .and_then(|field| match field.value.as_str() {
                "set" => Some(AddValidationSetLibraryEntryKind::ValidationSet),
                "rule" => Some(AddValidationSetLibraryEntryKind::GlobalRule),
                _ => None,
            })?;
        let index = entry
            .fields
            .iter()
            .find(|field| field.key == ADD_VALIDATION_SET_LIBRARY_PICKER_INDEX_FIELD)
            .and_then(|field| field.value.parse::<usize>().ok())?;

        Some(Self { kind, index })
    }
}

pub fn is_add_validation_set_library_picker(picker: &PickerData) -> bool {
    picker.title.as_deref() == Some(ADD_VALIDATION_SET_LIBRARY_PICKER_TITLE)
}

pub fn selected_library_entry_from_picker(
    picker: &PickerData,
) -> Option<AddValidationSetLibraryEntry> {
    if !is_add_validation_set_library_picker(picker) {
        return None;
    }

    AddValidationSetLibraryEntry::from_picker_entry(picker.selected_entry()?)
}

pub fn library_entry_from_picker_entry(
    entry: &PickerEntry,
) -> Option<AddValidationSetLibraryEntry> {
    AddValidationSetLibraryEntry::from_picker_entry(entry)
}

#[derive(Debug)]
pub struct AddValidationSetPageState {
    pub state: AddValidationSetState,
    pub editor: FormEditor<AddValidationSetState>,
    pub library_list_state: ListState,
    pub draft_rule_list_state: ListState,
    pub preview_rule_list_state: ListState,
    pub selected_draft_rule_index: Option<usize>,
    pub selected_library_entries: BTreeSet<AddValidationSetLibrarySelection>,
    pub new_set_draft_active: bool,
}

impl crate::pages::widgets::PageCanvasWidgets for AddValidationSetPageState {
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

impl Default for AddValidationSetPageState {
    fn default() -> Self {
        let state = AddValidationSetState::default();
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            library_list_state: ListState::default(),
            draft_rule_list_state: ListState::default(),
            preview_rule_list_state: ListState::default(),
            selected_draft_rule_index: None,
            selected_library_entries: BTreeSet::new(),
            new_set_draft_active: false,
        }
    }
}

impl AddValidationSetPageState {
    pub fn new(profile_name: String) -> Self {
        let state = AddValidationSetState {
            profile_name,
            ..AddValidationSetState::default()
        };
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            library_list_state: ListState::default(),
            draft_rule_list_state: ListState::default(),
            preview_rule_list_state: ListState::default(),
            selected_draft_rule_index: None,
            selected_library_entries: BTreeSet::new(),
            new_set_draft_active: false,
        }
    }

    pub fn sync_from_editor(&mut self) {
        self.state = self.editor.data_provider().clone();
    }

    pub fn sync_editor_from_state(&mut self) {
        *self.editor.data_provider_mut() = self.state.clone();
    }

    pub fn handle_key_event(
        &mut self,
        key_event: crossterm::event::KeyEvent,
    ) -> tui_pages::canvas::KeyEventOutcome {
        self.editor.handle_key_event(key_event)
    }

    pub fn mode(&self) -> AppMode {
        self.editor.mode()
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
        self.state.validation.has_unsaved_changes = changed;
    }

    pub fn sync_from_focus_query(&mut self, focus_query: &FocusQuery) {
        let Some(FocusTarget::SectionItem { section, item }) = &focus_query.current else {
            return;
        };

        match *section {
            ADD_VALIDATION_SET_SETS_SECTION => {
                if self.new_set_draft_active {
                    if *item < self.draft_rule_item_count() {
                        self.draft_rule_list_state.select(Some(*item));
                    }
                } else if *item < self.library_entries().len() {
                    self.library_list_state.select(Some(*item));
                    self.normalize_preview_rule_selection();
                }
            }
            ADD_VALIDATION_SET_PREVIEW_SECTION => {
                if *item < self.selected_preview_rule_item_count() {
                    self.preview_rule_list_state.select(Some(*item));
                }
            }
            _ => {}
        }
    }

    pub fn preview_text(&self) -> String {
        if self.new_set_draft_active {
            match self.selected_draft_rule_entry() {
                Some(AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index }) => {
                    let Some(item) = self.state.rule_items.get(rule_item_index) else {
                        return crate::tr!("preview-select-rule");
                    };
                    return format_rule_item_preview_text(&self.state, item);
                }
                Some(AddValidationSetDraftRuleEntry::GlobalRule(entry)) => {
                    let Some(rule) = self.state.reusable_rules.get(entry.index) else {
                        return crate::tr!("preview-select-rule");
                    };
                    let item = common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                        position: 0,
                        name: Some(rule.name.clone()),
                        description: rule.description.clone(),
                        source: Some(
                            common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                                rule.name.clone(),
                            ),
                        ),
                    };
                    return format_rule_item_preview_text(&self.state, &item);
                }
                None => return crate::tr!("preview-select-rule"),
            };
        }

        format_set_preview_text(self.editor.data_provider())
    }

    pub fn preview_title(&self) -> String {
        if self.new_set_draft_active {
            crate::tr!("validation-set-rule-preview-title")
        } else {
            crate::tr!("validation-set-set-preview-title")
        }
    }

    pub fn selected_rule_preview_data(&self) -> anyhow::Result<Option<RuleItemPreviewData>> {
        if self.new_set_draft_active {
            let Some(entry) = self.selected_draft_rule_entry() else {
                return Ok(None);
            };

            return match entry {
                AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index } => {
                    let Some(item) = self.state.rule_items.get(rule_item_index) else {
                        return Ok(None);
                    };
                    build_rule_item_preview_data(&self.state, item).map(Some)
                }
                AddValidationSetDraftRuleEntry::GlobalRule(entry) => {
                    let Some(rule) = self.state.reusable_rules.get(entry.index) else {
                        return Ok(None);
                    };
                    let item = common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                        position: 0,
                        name: Some(rule.name.clone()),
                        description: rule.description.clone(),
                        source: Some(
                            common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                                rule.name.clone(),
                            ),
                        ),
                    };
                    build_rule_item_preview_data(&self.state, &item).map(Some)
                }
            };
        }

        let Some(index) = self
            .draft_rule_list_state
            .selected()
            .filter(|index| *index < self.state.rule_items.len())
        else {
            return Ok(None);
        };

        build_rule_item_preview_data(&self.state, &self.state.rule_items[index]).map(Some)
    }

    pub fn preview_data_for_global_rule_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> anyhow::Result<Option<RuleItemPreviewData>> {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return Ok(None);
        }

        let Some(rule) = self.state.reusable_rules.get(entry.index) else {
            return Ok(None);
        };
        let item = common::proto::komp_ac::table_validation::ValidationSetRuleItem {
            position: 0,
            name: Some(rule.name.clone()),
            description: rule.description.clone(),
            source: Some(
                common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                    rule.name.clone(),
                ),
            ),
        };
        build_rule_item_preview_data(&self.state, &item).map(Some)
    }

    pub fn preview_data_for_library_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> anyhow::Result<Option<RuleItemPreviewData>> {
        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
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
                build_rule_item_preview_data(&self.state, &set.rule_items[index]).map(Some)
            }
            AddValidationSetLibraryEntryKind::GlobalRule => {
                self.preview_data_for_global_rule_entry(entry)
            }
        }
    }

    pub fn existing_selection_preview_data(&self) -> anyhow::Result<Option<RuleItemPreviewData>> {
        let Some(entry) = self.selected_library_entry() else {
            return Ok(None);
        };

        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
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
                build_rule_item_preview_data(&self.state, &set.rule_items[index]).map(Some)
            }
            AddValidationSetLibraryEntryKind::GlobalRule => {
                let Some(rule) = self.state.reusable_rules.get(entry.index) else {
                    return Ok(None);
                };
                let item = common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                    position: 0,
                    name: Some(rule.name.clone()),
                    description: rule.description.clone(),
                    source: Some(
                        common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                            rule.name.clone(),
                        ),
                    ),
                };
                build_rule_item_preview_data(&self.state, &item).map(Some)
            }
        }
    }

    pub fn selected_library_entry_count(&self) -> usize {
        self.selected_library_entries.len()
    }

    pub fn set_library_loaded(&mut self) {
        if self.state.validation_sets.is_empty() && self.state.reusable_rules.is_empty() {
            self.library_list_state.select(None);
            self.preview_rule_list_state.select(None);
        } else if self.library_list_state.selected().is_none() {
            self.apply_library_entry_by_position(0);
        } else if self
            .library_list_state
            .selected()
            .is_some_and(|index| index >= self.library_entries().len())
        {
            self.apply_library_entry_by_position(0);
        }
    }

    fn validate_for_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        let state_for_save = self.state_for_save();

        let draft = match SaveValidationSetDraft::try_from(&state_for_save) {
            Ok(draft) => draft,
            Err(error) => {
                return Ok(Some(AppAction::ShowDialog {
                    title: crate::tr!("dialog-save-error-title"),
                    message: error.to_string(),
                    buttons: vec![crate::tr!("common-ok")],
                    purpose: DialogPurpose::LoginFailed,
                }));
            }
        };

        if let Err(error) = validate_rule_items_for_save(&state_for_save, &draft.rule_items) {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: error.to_string(),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidationSet {
            draft: state_for_save,
        }))
    }

    fn state_for_save(&self) -> AddValidationSetState {
        let mut state = self.state.clone();
        let deselected_private_rule_keys = state.deselected_private_rule_keys.clone();
        state
            .rule_items
            .retain(|item| match private_rule_key(item) {
                Some(key) => !deselected_private_rule_keys.contains(&key),
                None => true,
            });
        for (position, item) in state.rule_items.iter_mut().enumerate() {
            item.position = position as i32;
        }
        state.deselected_private_rule_keys.clear();
        state
    }

    fn start_new_set(&mut self) {
        self.state.start_new_set();
        self.library_list_state.select(None);
        self.seed_new_set_from_selected_entries();
        self.new_set_draft_active = true;
        self.normalize_draft_rule_selection();
        self.set_has_unsaved_changes(false);
        self.sync_editor_from_state();
        let _ = self.editor.execute(CanvasAction::MoveFirstLine);
    }

    fn selected_new_set_has_user_progress(&self) -> bool {
        let draft = self.editor.data_provider();
        self.new_set_draft_active
            && (draft.has_unsaved_changes
                || !draft.rule_items.is_empty()
                || !draft.set_name_input.trim().is_empty()
                || !draft.description_input.trim().is_empty())
    }

    pub fn discard_new_set_draft_and_return_to_library(&mut self) -> FocusIntent {
        let _ = self.editor.execute(CanvasAction::ExitEditMode);
        self.new_set_draft_active = false;
        self.state.start_new_set();
        self.draft_rule_list_state.select(None);
        self.selected_draft_rule_index = None;
        self.set_has_unsaved_changes(false);
        self.sync_editor_from_state();
        crate::focus_manager::register_page_and_enter_section(
            self.focus_targets(),
            ADD_VALIDATION_SET_SETS_SECTION,
            self.library_item_count(),
            self.library_list_state.selected().unwrap_or(0),
        )
    }

    pub fn request_return_to_library(&mut self) -> FocusIntent {
        if !self.selected_new_set_has_user_progress() {
            return self.discard_new_set_draft_and_return_to_library();
        }

        crate::focus_manager::show_dialog(DialogData {
            title: crate::tr!("dialog-discard-new-set-title"),
            message: crate::tr!("dialog-discard-new-set-message"),
            buttons: vec![crate::tr!("common-discard"), crate::tr!("common-cancel")],
            purpose: Some(DialogPurpose::DiscardValidationSetDraft),
            is_loading: false,
        })
    }

    fn confirm_new_set(&mut self) -> FocusIntent {
        let _ = self.editor.execute(CanvasAction::MoveFirstLine);
        crate::focus_manager::register_page(self.focus_targets())
    }

    fn open_private_rule(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        Ok(Some(AppAction::OpenAddValidationRuleForSet {
            draft: self.state.clone(),
        }))
    }

    pub fn library_entries(&self) -> Vec<AddValidationSetLibraryEntry> {
        let mut entries =
            Vec::with_capacity(self.state.validation_sets.len() + self.state.reusable_rules.len());
        entries.extend(
            self.state
                .validation_sets
                .iter()
                .enumerate()
                .map(|(index, _)| AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::ValidationSet,
                    index,
                }),
        );
        entries.extend(
            self.state
                .reusable_rules
                .iter()
                .enumerate()
                .map(|(index, _)| AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index,
                }),
        );
        entries
    }

    pub fn library_item_count(&self) -> usize {
        self.state.validation_sets.len() + self.state.reusable_rules.len()
    }

    pub fn apply_library_entry(&mut self, entry: AddValidationSetLibraryEntry) {
        let selected_position = match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => Some(entry.index),
            AddValidationSetLibraryEntryKind::GlobalRule => {
                Some(self.state.validation_sets.len() + entry.index)
            }
        };
        self.library_list_state.select(selected_position);
        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
                self.state.select_existing_set(entry.index);
            }
            AddValidationSetLibraryEntryKind::GlobalRule => {
                self.state.select_global_rule_for_item(entry.index);
            }
        }
        self.normalize_preview_rule_selection();
        self.sync_editor_from_state();
    }

    pub fn remove_selected_draft_rule(&mut self) {
        let Some(index) = self.selected_draft_rule_index else {
            return;
        };
        if index >= self.state.rule_items.len() {
            return;
        }

        self.state.rule_items.remove(index);
        self.selected_draft_rule_index = None;
        for (position, item) in self.state.rule_items.iter_mut().enumerate() {
            item.position = position as i32;
        }
        self.normalize_draft_rule_selection();
        self.sync_editor_from_state();
    }

    fn refresh_draft_rule_focus_targets(&self, item: usize) -> FocusIntent {
        crate::focus_manager::register_page_and_enter_section(
            self.focus_targets(),
            ADD_VALIDATION_SET_SETS_SECTION,
            self.draft_rule_item_count(),
            item,
        )
    }

    pub fn apply_library_entry_by_position(&mut self, position: usize) {
        let Some(entry) = self.library_entries().get(position).copied() else {
            return;
        };

        self.library_list_state.select(Some(position));
        self.apply_library_entry(entry);
    }

    pub fn toggle_library_entry(&mut self, entry: AddValidationSetLibraryEntry) {
        let Some(selection) = self.selection_for_entry(entry) else {
            return;
        };

        if !self.selected_library_entries.insert(selection.clone()) {
            self.selected_library_entries.remove(&selection);
        }
    }

    pub fn toggle_library_entry_by_position(&mut self, position: usize) {
        let Some(entry) = self.library_entries().get(position).copied() else {
            return;
        };

        self.library_list_state.select(Some(position));
        self.toggle_library_entry(entry);
    }

    pub fn focus_library_entry(&mut self, entry: AddValidationSetLibraryEntry) -> Option<usize> {
        let position = self
            .library_entries()
            .iter()
            .position(|candidate| *candidate == entry)?;
        self.library_list_state.select(Some(position));
        self.normalize_preview_rule_selection();
        Some(position)
    }

    pub fn draft_global_rule_entries(&self) -> Vec<AddValidationSetLibraryEntry> {
        let mut entries = self
            .state
            .reusable_rules
            .iter()
            .enumerate()
            .map(|(index, _)| AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index,
            })
            .collect::<Vec<_>>();

        entries.sort_by(|left, right| {
            self.is_global_rule_entry_in_draft(*right)
                .cmp(&self.is_global_rule_entry_in_draft(*left))
                .then_with(|| left.index.cmp(&right.index))
        });
        entries
    }

    pub fn draft_rule_entries(&self) -> Vec<AddValidationSetDraftRuleEntry> {
        let mut entries = self
            .state
            .rule_items
            .iter()
            .enumerate()
            .filter_map(|(rule_item_index, item)| {
                matches!(
                    item.source.as_ref(),
                    Some(
                        common::proto::komp_ac::table_validation::validation_set_rule_item::Source::InlineValidation(_)
                    )
                )
                .then_some(AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index })
            })
            .collect::<Vec<_>>();

        entries.extend(
            self.draft_global_rule_entries()
                .into_iter()
                .map(AddValidationSetDraftRuleEntry::GlobalRule),
        );
        entries
    }

    pub fn draft_rule_item_count(&self) -> usize {
        self.draft_rule_entries().len()
    }

    pub fn selected_draft_rule_entry(&self) -> Option<AddValidationSetDraftRuleEntry> {
        let index = self.draft_rule_list_state.selected()?;
        self.draft_rule_entries().get(index).copied()
    }

    pub fn selected_draft_global_rule_entry(&self) -> Option<AddValidationSetLibraryEntry> {
        match self.selected_draft_rule_entry()? {
            AddValidationSetDraftRuleEntry::GlobalRule(entry) => Some(entry),
            AddValidationSetDraftRuleEntry::PrivateRule { .. } => None,
        }
    }

    pub fn is_private_rule_selected(&self, rule_item_index: usize) -> bool {
        let Some(item) = self.state.rule_items.get(rule_item_index) else {
            return false;
        };
        let Some(key) = private_rule_key(item) else {
            return false;
        };

        !self.state.deselected_private_rule_keys.contains(&key)
    }

    pub fn toggle_private_rule_in_draft(&mut self, rule_item_index: usize) -> Option<usize> {
        let item = self.state.rule_items.get(rule_item_index)?;
        let key = private_rule_key(item)?;

        if !self.state.deselected_private_rule_keys.insert(key.clone()) {
            self.state.deselected_private_rule_keys.remove(&key);
        }

        self.selected_draft_rule_index = None;
        self.set_has_unsaved_changes(true);
        self.sync_editor_from_state();

        self.draft_rule_entries().iter().position(|draft_entry| {
            *draft_entry == AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index }
        })
    }

    pub fn focus_draft_global_rule_entry(
        &mut self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<usize> {
        let position = self.draft_rule_entries().iter().position(|draft_entry| {
            *draft_entry == AddValidationSetDraftRuleEntry::GlobalRule(entry)
        })?;

        self.draft_rule_list_state.select(Some(position));
        self.selected_draft_rule_index = None;
        Some(position)
    }

    pub fn is_global_rule_entry_in_draft(&self, entry: AddValidationSetLibraryEntry) -> bool {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return false;
        }

        let Some(rule) = self.state.reusable_rules.get(entry.index) else {
            return false;
        };

        self.selection_for_entry(entry)
            .is_some_and(|selection| self.selected_library_entries.contains(&selection))
            || self.state.rule_items.iter().any(|item| {
                matches!(
                    item.source.as_ref(),
                    Some(
                        common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                            rule_name,
                        )
                    ) if rule_name == &rule.name
                ) || matches!(
                    item.source.as_ref(),
                    Some(
                        common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleId(
                            rule_id,
                        )
                    ) if rule.id == Some(*rule_id)
                )
            })
    }

    fn draft_has_global_rule_entry(&self, entry: AddValidationSetLibraryEntry) -> bool {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return false;
        }

        let Some(rule) = self.state.reusable_rules.get(entry.index) else {
            return false;
        };

        self.state.rule_items.iter().any(|item| {
            matches!(
                item.source.as_ref(),
                Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        rule_name,
                    )
                ) if rule_name == &rule.name
            ) || matches!(
                item.source.as_ref(),
                Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleId(
                        rule_id,
                    )
                ) if rule.id == Some(*rule_id)
            )
        })
    }

    pub fn add_global_rule_to_draft(
        &mut self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<usize> {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return None;
        }

        let rule = self.state.reusable_rules.get(entry.index)?.clone();

        if !self.draft_has_global_rule_entry(entry) {
            self.state.rule_items.push(common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some(rule.name.clone()),
                description: rule
                    .description
                    .clone()
                    .filter(|description| !description.trim().is_empty()),
                source: Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        rule.name.clone(),
                    ),
                ),
            });
        }

        if let Some(selection) = self.selection_for_entry(entry) {
            self.selected_library_entries.insert(selection);
        }

        for (position, item) in self.state.rule_items.iter_mut().enumerate() {
            item.position = position as i32;
        }

        self.selected_draft_rule_index = None;
        self.set_has_unsaved_changes(true);
        self.sync_editor_from_state();

        self.draft_global_rule_entries()
            .iter()
            .position(|draft_entry| *draft_entry == entry)
    }

    pub fn toggle_global_rule_in_draft(
        &mut self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<usize> {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::GlobalRule) {
            return None;
        }

        if !self.is_global_rule_entry_in_draft(entry) {
            return self.add_global_rule_to_draft(entry);
        }

        let rule = self.state.reusable_rules.get(entry.index)?.clone();
        self.state.rule_items.retain(|item| {
            !(matches!(
                item.source.as_ref(),
                Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        rule_name,
                    )
                ) if rule_name == &rule.name
            ) || matches!(
                item.source.as_ref(),
                Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleId(
                        rule_id,
                    )
                ) if rule.id == Some(*rule_id)
            ))
        });
        if let Some(selection) = self.selection_for_entry(entry) {
            self.selected_library_entries.remove(&selection);
        }

        for (position, item) in self.state.rule_items.iter_mut().enumerate() {
            item.position = position as i32;
        }

        self.selected_draft_rule_index = None;
        self.set_has_unsaved_changes(true);
        self.sync_editor_from_state();

        self.draft_rule_entries().iter().position(|draft_entry| {
            *draft_entry == AddValidationSetDraftRuleEntry::GlobalRule(entry)
        })
    }

    pub fn is_library_entry_selected(&self, entry: AddValidationSetLibraryEntry) -> bool {
        self.selection_for_entry(entry)
            .is_some_and(|selection| self.selected_library_entries.contains(&selection))
    }

    pub fn selected_set_name(&self) -> Option<&str> {
        let index = self.library_list_state.selected()?;
        let entry = self.library_entries().get(index).copied()?;
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::ValidationSet) {
            return None;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.name.as_str())
    }

    pub fn build_library_picker(&self) -> PickerData {
        let mut picker = PickerData::with_entries(self.current_library_picker_entries())
            .with_field_weights(client_field_weights());
        picker.title = Some(ADD_VALIDATION_SET_LIBRARY_PICKER_TITLE.to_string());
        if self.new_set_draft_active {
            picker.query_placeholder = crate::tr!("picker-search-global-rules");
            picker.empty_preview = crate::tr!("picker-no-global-rules");
        } else {
            picker.query_placeholder = crate::tr!("picker-search-sets-and-rules");
            picker.empty_preview = crate::tr!("picker-no-sets-or-rules");
        }
        picker.set_scopes(self.current_library_picker_scopes());
        picker
    }

    pub fn sync_library_picker(&self, picker: &mut PickerData) {
        picker.title = Some(ADD_VALIDATION_SET_LIBRARY_PICKER_TITLE.to_string());
        if self.new_set_draft_active {
            picker.query_placeholder = crate::tr!("picker-search-global-rules");
            picker.empty_preview = crate::tr!("picker-no-global-rules");
        } else {
            picker.query_placeholder = crate::tr!("picker-search-sets-and-rules");
            picker.empty_preview = crate::tr!("picker-no-sets-or-rules");
        }
        picker.set_scopes(self.current_library_picker_scopes());
        picker.set_entries(self.current_library_picker_entries());
    }

    fn current_library_picker_scopes(&self) -> Vec<PickerScope> {
        if self.new_set_draft_active {
            vec![
                PickerScope::new(
                    "rule",
                    crate::tr!("validation-set-scope-global-rule"),
                    vec![ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD.to_string()],
                )
                .with_aliases(["rules"])
                .with_completion_key(ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD),
            ]
        } else {
            self.library_picker_scopes()
        }
    }

    fn current_library_picker_entries(&self) -> Vec<PickerEntry> {
        if self.new_set_draft_active {
            self.draft_global_rule_entries()
                .into_iter()
                .filter_map(|entry| self.library_entry_picker_entry(entry))
                .collect()
        } else {
            self.library_picker_entries()
        }
    }

    fn library_picker_scopes(&self) -> Vec<PickerScope> {
        vec![
            PickerScope::new(
                "set",
                crate::tr!("validation-set-scope-validation-set"),
                vec![ADD_VALIDATION_SET_LIBRARY_PICKER_SET_FIELD.to_string()],
            )
            .with_aliases(["sets"])
            .with_completion_key(ADD_VALIDATION_SET_LIBRARY_PICKER_SET_FIELD),
            PickerScope::new(
                "rule",
                crate::tr!("validation-set-scope-global-rule"),
                vec![ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD.to_string()],
            )
            .with_aliases(["rules"])
            .with_completion_key(ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD),
        ]
    }

    fn library_picker_entries(&self) -> Vec<PickerEntry> {
        self.library_entries()
            .into_iter()
            .filter_map(|entry| self.library_entry_picker_entry(entry))
            .collect()
    }

    fn library_entry_picker_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<PickerEntry> {
        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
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
                            ADD_VALIDATION_SET_LIBRARY_PICKER_KIND_FIELD,
                            entry.picker_kind_value(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_SET_LIBRARY_PICKER_INDEX_FIELD,
                            entry.index.to_string(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_SET_LIBRARY_PICKER_SET_FIELD,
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
            AddValidationSetLibraryEntryKind::GlobalRule => {
                let rule = self.state.reusable_rules.get(entry.index)?;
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
                            ADD_VALIDATION_SET_LIBRARY_PICKER_KIND_FIELD,
                            entry.picker_kind_value(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_SET_LIBRARY_PICKER_INDEX_FIELD,
                            entry.index.to_string(),
                        ),
                        PickerField::new(
                            ADD_VALIDATION_SET_LIBRARY_PICKER_RULE_FIELD,
                            format!("{} {}", rule.name, raw_description),
                        ),
                        PickerField::new("kind_label", "rule"),
                        PickerField::new("description", description),
                    ]),
                )
            }
        }
    }

    fn selection_for_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<AddValidationSetLibrarySelection> {
        match entry.kind {
            AddValidationSetLibraryEntryKind::ValidationSet => {
                self.state.validation_sets.get(entry.index).map(|set| {
                    AddValidationSetLibrarySelection {
                        kind: entry.kind,
                        name: set.name.clone(),
                    }
                })
            }
            AddValidationSetLibraryEntryKind::GlobalRule => {
                self.state.reusable_rules.get(entry.index).map(|rule| {
                    AddValidationSetLibrarySelection {
                        kind: entry.kind,
                        name: rule.name.clone(),
                    }
                })
            }
        }
    }

    fn seed_new_set_from_selected_entries(&mut self) {
        let mut seeded_items = Vec::new();

        for entry in self.library_entries() {
            if !self.is_library_entry_selected(entry) {
                continue;
            }

            match entry.kind {
                AddValidationSetLibraryEntryKind::ValidationSet => {
                    if let Some(set) = self.state.validation_sets.get(entry.index) {
                        seeded_items.extend(set.rule_items.clone());
                    }
                }
                AddValidationSetLibraryEntryKind::GlobalRule => {
                    if let Some(rule) = self.state.reusable_rules.get(entry.index) {
                        seeded_items.push(common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                            position: 0,
                            name: Some(rule.name.clone()),
                            description: rule
                                .description
                                .clone()
                                .filter(|description| !description.trim().is_empty()),
                            source: Some(
                                common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                                    rule.name.clone(),
                                ),
                            ),
                        });
                    }
                }
            }
        }

        for (index, item) in seeded_items.iter_mut().enumerate() {
            item.position = index as i32;
        }

        self.state.rule_items = seeded_items;
    }

    fn normalize_draft_rule_selection(&mut self) {
        if self.state.rule_items.is_empty() {
            self.draft_rule_list_state.select(None);
            self.selected_draft_rule_index = None;
        } else {
            let focused = self
                .draft_rule_list_state
                .selected()
                .map(|index| index.min(self.state.rule_items.len() - 1));
            let selected = self
                .selected_draft_rule_index
                .map(|index| index.min(self.state.rule_items.len() - 1));
            self.draft_rule_list_state.select(focused);
            self.selected_draft_rule_index = selected;
        }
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

        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::ValidationSet) {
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
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::ValidationSet) {
            return None;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.rule_items.as_slice())
    }

    pub fn rule_items_for_library_entry(
        &self,
        entry: AddValidationSetLibraryEntry,
    ) -> Option<&[common::proto::komp_ac::table_validation::ValidationSetRuleItem]> {
        if !matches!(entry.kind, AddValidationSetLibraryEntryKind::ValidationSet) {
            return None;
        }

        self.state
            .validation_sets
            .get(entry.index)
            .map(|set| set.rule_items.as_slice())
    }

    pub fn selected_library_entry(&self) -> Option<AddValidationSetLibraryEntry> {
        let index = self.library_list_state.selected()?;
        self.library_entries().get(index).copied()
    }

    pub fn selected_delete_targets(&self) -> Vec<AddValidationSetDeleteTarget> {
        self.selected_library_entries
            .iter()
            .map(|selection| match selection.kind {
                AddValidationSetLibraryEntryKind::ValidationSet => {
                    AddValidationSetDeleteTarget::ValidationSet {
                        name: selection.name.clone(),
                    }
                }
                AddValidationSetLibraryEntryKind::GlobalRule => {
                    AddValidationSetDeleteTarget::GlobalRule {
                        name: selection.name.clone(),
                    }
                }
            })
            .collect()
    }

    pub fn remove_library_targets(&mut self, targets: &[AddValidationSetDeleteTarget]) {
        let set_names = targets
            .iter()
            .filter_map(|target| match target {
                AddValidationSetDeleteTarget::ValidationSet { name } => Some(name.as_str()),
                AddValidationSetDeleteTarget::GlobalRule { .. } => None,
            })
            .collect::<BTreeSet<_>>();
        let rule_names = targets
            .iter()
            .filter_map(|target| match target {
                AddValidationSetDeleteTarget::GlobalRule { name } => Some(name.as_str()),
                AddValidationSetDeleteTarget::ValidationSet { .. } => None,
            })
            .collect::<BTreeSet<_>>();

        self.state
            .validation_sets
            .retain(|set| !set_names.contains(set.name.as_str()));
        self.state.validation_set_names = self
            .state
            .validation_sets
            .iter()
            .map(|set| set.name.clone())
            .collect();
        self.state
            .reusable_rules
            .retain(|rule| !rule_names.contains(rule.name.as_str()));
        self.state.reusable_rule_names = self
            .state
            .reusable_rules
            .iter()
            .map(|rule| rule.name.clone())
            .collect();

        self.selected_library_entries.clear();
        self.state.start_new_set();
        self.normalize_preview_rule_selection();
        self.set_library_loaded();
        self.set_has_unsaved_changes(false);
        self.sync_editor_from_state();
    }

    pub fn remove_current_library_seed_selection(&mut self) {
        let Some(index) = self.library_list_state.selected() else {
            return;
        };
        let Some(entry) = self.library_entries().get(index).copied() else {
            return;
        };
        let Some(selection) = self.selection_for_entry(entry) else {
            return;
        };
        self.selected_library_entries.remove(&selection);
    }

    pub fn button_label(button: AddValidationSetButton, _in_new_set_draft: bool) -> String {
        match button {
            AddValidationSetButton::NewSet => crate::tr!("validation-set-btn-new-set"),
            AddValidationSetButton::SaveSet => crate::tr!("validation-set-btn-save-set"),
            AddValidationSetButton::AddGlobalRule => crate::tr!("validation-set-btn-unselect"),
            AddValidationSetButton::PrivateRule => crate::tr!("validation-set-btn-private-rule"),
            AddValidationSetButton::GlobalRule => crate::tr!("validation-set-btn-global-rule"),
            AddValidationSetButton::Remove => crate::tr!("common-remove"),
            AddValidationSetButton::Cancel => crate::tr!("common-cancel"),
        }
    }

    pub fn visible_buttons(&self) -> Vec<AddValidationSetButton> {
        let mut buttons = Vec::new();
        if !self.new_set_draft_active {
            buttons.push(AddValidationSetButton::NewSet);
            buttons.push(AddValidationSetButton::GlobalRule);
            buttons.push(AddValidationSetButton::Remove);
            buttons.push(AddValidationSetButton::Cancel);
            return buttons;
        }
        buttons.push(AddValidationSetButton::SaveSet);
        buttons.push(AddValidationSetButton::PrivateRule);
        buttons.push(AddValidationSetButton::Cancel);
        buttons
    }
}

impl ActionHandler for AddValidationSetPageState {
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
                AppAction::ToggleAddValidationSetLibrarySearch,
            )),
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.validate_for_save().map(Into::into)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(PageActionResult::app(AppAction::CloseCurrentBuffer))
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Exit) => {
                if self.new_set_draft_active {
                    Ok(PageActionResult::focus(self.request_return_to_library()))
                } else {
                    Ok(PageActionResult::none())
                }
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                } else if matches!(focus, FocusTarget::Picker) {
                    return Ok(PageActionResult::app(
                        AppAction::SelectAddValidationSetLibrarySearchResult,
                    ));
                } else if let FocusTarget::Section(section) = focus {
                    match *section {
                        ADD_VALIDATION_SET_SETS_SECTION => {
                            let item_count = if self.new_set_draft_active {
                                self.draft_rule_item_count()
                            } else {
                                self.library_item_count()
                            };
                            if item_count > 0 {
                                return Ok(PageActionResult::focus(
                                    crate::focus_manager::FocusIntent::EnterSection { item_count },
                                ));
                            }
                        }
                        ADD_VALIDATION_SET_PREVIEW_SECTION => {
                            if !self.new_set_draft_active {
                                let item_count = self.selected_preview_rule_item_count();
                                if item_count > 0 {
                                    return Ok(PageActionResult::focus(
                                        crate::focus_manager::FocusIntent::EnterSection {
                                            item_count,
                                        },
                                    ));
                                }
                            }
                        }
                        _ => {}
                    }
                } else if let FocusTarget::SectionItem { section, item } = focus {
                    match *section {
                        ADD_VALIDATION_SET_SETS_SECTION => {
                            if self.new_set_draft_active && *item < self.draft_rule_item_count() {
                                self.draft_rule_list_state.select(Some(*item));
                                match self.selected_draft_rule_entry() {
                                    Some(AddValidationSetDraftRuleEntry::PrivateRule {
                                        rule_item_index,
                                    }) => {
                                        let selected_item = self
                                            .toggle_private_rule_in_draft(rule_item_index)
                                            .unwrap_or(*item);
                                        return Ok(PageActionResult::focus(
                                            self.refresh_draft_rule_focus_targets(selected_item),
                                        ));
                                    }
                                    Some(AddValidationSetDraftRuleEntry::GlobalRule(entry)) => {
                                        let selected_item = self
                                            .toggle_global_rule_in_draft(entry)
                                            .unwrap_or(*item);
                                        return Ok(PageActionResult::focus(
                                            self.refresh_draft_rule_focus_targets(selected_item),
                                        ));
                                    }
                                    None => return Ok(PageActionResult::unhandled()),
                                }
                            } else if *item < self.library_item_count() {
                                self.toggle_library_entry_by_position(*item);
                            }
                        }
                        ADD_VALIDATION_SET_PREVIEW_SECTION => {}
                        _ => {}
                    }
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::unhandled()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddValidationSetButton::from_index(index) else {
            return Ok(PageActionResult::unhandled());
        };

        match button {
            AddValidationSetButton::NewSet => {
                self.start_new_set();
                Ok(PageActionResult::focus(self.confirm_new_set()))
            }
            AddValidationSetButton::SaveSet => self.validate_for_save().map(Into::into),
            AddValidationSetButton::AddGlobalRule => {
                if self.new_set_draft_active {
                    Ok(PageActionResult::none())
                } else {
                    self.remove_current_library_seed_selection();
                    Ok(PageActionResult::none())
                }
            }
            AddValidationSetButton::PrivateRule => self.open_private_rule().map(Into::into),
            AddValidationSetButton::GlobalRule => {
                Ok(PageActionResult::app(AppAction::OpenAddValidationRule {
                    profile_name: self.state.profile_name.clone(),
                    set_local: false,
                    return_to_set: true,
                }))
            }
            AddValidationSetButton::Remove => {
                if self.new_set_draft_active {
                    return Ok(PageActionResult::none());
                }

                let targets = self.selected_delete_targets();
                if targets.is_empty() {
                    return Ok(PageActionResult::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-remove-error-title"),
                        message: crate::tr!("validation-set-no-rule-selected"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: DialogPurpose::LoginFailed,
                    }));
                }

                Ok(PageActionResult::app(
                    AppAction::ConfirmDeleteValidationSetLibraryItems { targets },
                ))
            }
            AddValidationSetButton::Cancel => {
                if self.new_set_draft_active {
                    Ok(PageActionResult::focus(
                        self.discard_new_set_draft_and_return_to_library(),
                    ))
                } else {
                    Ok(PageActionResult::app(AppAction::CloseCurrentBuffer))
                }
            }
        }
    }
}

impl Focusable for AddValidationSetPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut builder = PageFocusBuilder::new();
        if self.new_set_draft_active {
            builder = builder.canvas_fields(self.editor.data_provider().field_count());
        }

        builder = builder.section(ADD_VALIDATION_SET_SETS_SECTION);
        if !self.new_set_draft_active && self.selected_preview_rule_item_count() > 0 {
            builder = builder.section(ADD_VALIDATION_SET_PREVIEW_SECTION);
        }
        for button in self.visible_buttons() {
            builder = builder.button(button.index());
        }

        builder.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::table_validation::{
        ValidationRuleDefinition, ValidationSetDefinition,
    };

    fn build_app_state() -> crate::state::app::state::AppState {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (change_password_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_validation_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let (import_tx, _) = tokio::sync::mpsc::channel(1);
        crate::state::app::state::AppState::new(
            login_tx,
            register_tx,
            change_password_tx,
            save_table_tx,
            save_logic_tx,
            save_validation_tx,
            save_form_tx,
            import_tx,
        )
        .expect("app state should build")
    }

    #[test]
    fn library_entries_list_sets_before_rules() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        assert_eq!(
            page.library_entries(),
            vec![
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::ValidationSet,
                    index: 0,
                },
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 0,
                },
            ]
        );
    }

    #[test]
    fn selected_library_entry_from_picker_recovers_entry_metadata() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        let mut picker = page.build_library_picker();
        picker.input_mut().set_text("required");
        picker.refresh_filter();

        assert_eq!(
            selected_library_entry_from_picker(&picker),
            Some(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );
    }

    #[test]
    fn library_picker_supports_bare_set_scope() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        let mut picker = page.build_library_picker();
        picker.input_mut().set_text("%set");
        picker.refresh_filter();

        let labels = picker
            .visible_entries()
            .map(|(_, entry)| entry.label.as_str())
            .collect::<Vec<_>>();

        assert_eq!(labels, vec!["base"]);
    }

    #[test]
    fn toggled_global_rule_is_seeded_into_new_set() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });
        page.start_new_set();

        assert_eq!(page.state.rule_items.len(), 1);
        assert_eq!(page.state.rule_items[0].name.as_deref(), Some("required"));
    }

    #[test]
    fn selecting_library_section_does_not_start_new_set() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::Section(ADD_VALIDATION_SET_SETS_SECTION),
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .expect("selecting library section should succeed");

        assert!(!page.new_set_draft_active);
        assert_eq!(
            result.focus_intent,
            Some(FocusIntent::EnterSection { item_count: 1 })
        );
    }

    #[test]
    fn library_entry_can_be_focused_from_picker_selection() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);

        let position = page
            .focus_library_entry(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
            .expect("global rule should be focusable");

        assert_eq!(position, 1);
        assert_eq!(page.library_list_state.selected(), Some(1));
    }

    #[test]
    fn new_set_focus_targets_start_with_canvas_fields() {
        let mut page = AddValidationSetPageState::default();
        page.start_new_set();

        assert_eq!(
            page.focus_targets()[..3],
            [
                FocusTarget::CanvasField(0),
                FocusTarget::CanvasField(1),
                FocusTarget::Section(ADD_VALIDATION_SET_SETS_SECTION),
            ]
        );
    }

    #[test]
    fn existing_set_with_rules_exposes_preview_section() {
        let mut page = AddValidationSetPageState::default();
        page.state.set_validation_sets(vec![ValidationSetDefinition {
            name: "base".to_string(),
            description: None,
            rule_items: vec![common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some("required".to_string()),
                description: None,
                source: Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::InlineValidation(
                        common::proto::komp_ac::table_validation::FieldValidation {
                            data_key: String::new(),
                            limits: None,
                            pattern: None,
                            allowed_values: None,
                            external_validation_enabled: false,
                            mask: None,
                            required: true,
                            locked: false,
                        },
                    ),
                ),
            }],
            resolved_validation: None,
        }]);

        page.apply_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::ValidationSet,
            index: 0,
        });

        assert!(
            page.focus_targets()
                .contains(&FocusTarget::Section(ADD_VALIDATION_SET_PREVIEW_SECTION))
        );
        assert_eq!(page.preview_rule_list_state.selected(), Some(0));
    }

    #[test]
    fn cancel_in_new_set_dismisses_draft_immediately() {
        let mut page = AddValidationSetPageState::default();
        page.start_new_set();
        page.state.set_name_input = "draft".to_string();
        page.sync_editor_from_state();

        let result = page
            .handle_button(AddValidationSetButton::Cancel.index())
            .expect("cancel should succeed");

        assert!(result.app_action.is_none());
        assert_eq!(
            result.focus_intent,
            Some(crate::focus_manager::register_page_and_enter_section(
                page.focus_targets(),
                ADD_VALIDATION_SET_SETS_SECTION,
                page.library_item_count(),
                0,
            ))
        );
        assert!(!page.new_set_draft_active);
    }

    #[test]
    fn new_set_button_is_hidden_in_draft_mode() {
        let mut page = AddValidationSetPageState::default();
        assert!(
            page.visible_buttons()
                .contains(&AddValidationSetButton::NewSet)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::SaveSet)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::PrivateRule)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );
        assert!(
            page.visible_buttons()
                .contains(&AddValidationSetButton::Remove)
        );

        page.start_new_set();

        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::NewSet)
        );
        assert!(
            page.visible_buttons()
                .contains(&AddValidationSetButton::SaveSet)
        );
        assert!(
            page.visible_buttons()
                .contains(&AddValidationSetButton::PrivateRule)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::GlobalRule)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::Remove)
        );
    }

    #[test]
    fn remove_rule_button_is_hidden_in_draft_mode() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });
        page.start_new_set();

        assert_eq!(
            page.visible_buttons(),
            vec![
                AddValidationSetButton::SaveSet,
                AddValidationSetButton::PrivateRule,
                AddValidationSetButton::Cancel,
            ]
        );

        page.selected_draft_rule_index = Some(0);

        assert_eq!(
            page.visible_buttons(),
            vec![
                AddValidationSetButton::SaveSet,
                AddValidationSetButton::PrivateRule,
                AddValidationSetButton::Cancel,
            ]
        );
    }

    #[test]
    fn draft_preview_uses_selected_rule_preview_text() {
        let mut page = AddValidationSetPageState::default();
        page.new_set_draft_active = true;
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: Some(common::proto::komp_ac::table_validation::FieldValidation {
                    data_key: String::new(),
                    limits: None,
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: true,
                    locked: false,
                }),
            }]);
        page.state.rule_items = vec![common::proto::komp_ac::table_validation::ValidationSetRuleItem {
            position: 0,
            name: Some("required".to_string()),
            description: Some("must exist".to_string()),
            source: Some(
                common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                    "required".to_string(),
                ),
            ),
        }];
        page.draft_rule_list_state.select(Some(0));

        let preview = page.preview_text();

        assert_eq!(
            page.preview_title(),
            crate::tr!("validation-set-rule-preview-title")
        );
        assert!(preview.contains("Rule name: required"));
        assert!(preview.contains("Inline ValidationSetRuleItem payload"));
        assert!(!preview.contains("Set name:"));
    }

    #[test]
    fn selecting_draft_global_rule_adds_and_marks_it() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);
        page.new_set_draft_active = true;
        page.draft_rule_list_state.select(Some(0));

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::SectionItem {
                    section: ADD_VALIDATION_SET_SETS_SECTION,
                    item: 0,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .expect("selecting a draft rule should succeed");

        assert_eq!(page.state.rule_items.len(), 1);
        assert_eq!(page.state.rule_items[0].name.as_deref(), Some("required"));
        assert!(
            page.is_global_rule_entry_in_draft(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );
        assert_eq!(
            result.focus_intent,
            Some(crate::focus_manager::register_page_and_enter_section(
                page.focus_targets(),
                ADD_VALIDATION_SET_SETS_SECTION,
                1,
                0,
            ))
        );
        assert_eq!(page.selected_draft_rule_index, None);
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );
    }

    #[test]
    fn picker_toggle_is_available_in_new_set_draft() {
        let mut page = AddValidationSetPageState::default();
        page.start_new_set();

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::Section(ADD_VALIDATION_SET_SETS_SECTION),
                &ResolvedAction::Keybind(KeybindAction::CommandLine(
                    crate::interaction::action::KeybindActionCommand::PickerToggle,
                )),
            )
            .expect("picker toggle should succeed");

        assert!(matches!(
            result.app_action,
            Some(AppAction::ToggleAddValidationSetLibrarySearch)
        ));
    }

    #[test]
    fn picker_toggle_is_available_outside_global_rules_in_new_set_draft() {
        let mut page = AddValidationSetPageState::default();
        page.start_new_set();

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::CanvasField(0),
                &ResolvedAction::Keybind(KeybindAction::CommandLine(
                    crate::interaction::action::KeybindActionCommand::PickerToggle,
                )),
            )
            .expect("picker toggle should succeed");

        assert!(matches!(
            result.app_action,
            Some(AppAction::ToggleAddValidationSetLibrarySearch)
        ));
    }

    #[test]
    fn draft_picker_contains_only_global_rules() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: Some("must exist".to_string()),
                validation: None,
            }]);
        page.start_new_set();

        let mut picker = page.build_library_picker();
        picker.input_mut().set_text("base");
        picker.refresh_filter();
        assert_eq!(picker.filtered_len(), 0);

        picker.input_mut().set_text("required");
        picker.refresh_filter();
        assert_eq!(
            selected_library_entry_from_picker(&picker),
            Some(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );
    }

    #[test]
    fn draft_global_rules_are_sorted_with_selected_rules_first() {
        let mut page = AddValidationSetPageState::default();
        page.state.set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(0),
                name: "available".to_string(),
                description: None,
                validation: None,
            },
            ValidationRuleDefinition {
                id: Some(1),
                name: "selected".to_string(),
                description: None,
                validation: None,
            },
        ]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 1,
        });
        page.start_new_set();

        assert_eq!(
            page.draft_global_rule_entries(),
            vec![
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 1,
                },
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 0,
                },
            ]
        );
        assert!(
            page.is_global_rule_entry_in_draft(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 1,
            })
        );
    }

    #[test]
    fn adding_draft_global_rule_moves_it_to_selected_group() {
        let mut page = AddValidationSetPageState::default();
        page.state.set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(0),
                name: "available".to_string(),
                description: None,
                validation: None,
            },
            ValidationRuleDefinition {
                id: Some(1),
                name: "picked".to_string(),
                description: None,
                validation: None,
            },
        ]);
        page.start_new_set();

        let position = page
            .add_global_rule_to_draft(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 1,
            })
            .expect("global rule should be added");

        assert_eq!(position, 0);
        assert_eq!(page.state.rule_items.len(), 1);
        assert_eq!(page.state.rule_items[0].name.as_deref(), Some("picked"));
        assert_eq!(page.draft_global_rule_entries()[0].index, 1);
        assert!(page.state.has_unsaved_changes);
    }

    #[test]
    fn selecting_selected_global_rule_removes_it_from_draft() {
        let mut page = AddValidationSetPageState::default();
        page.state.set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(0),
                name: "picked".to_string(),
                description: None,
                validation: None,
            },
            ValidationRuleDefinition {
                id: Some(1),
                name: "available".to_string(),
                description: None,
                validation: None,
            },
        ]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });
        page.start_new_set();

        let result = page
            .handle_action(
                &build_app_state(),
                &FocusTarget::SectionItem {
                    section: ADD_VALIDATION_SET_SETS_SECTION,
                    item: 0,
                },
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .expect("selecting selected global rule should succeed");

        assert!(page.state.rule_items.is_empty());
        assert!(
            !page.is_global_rule_entry_in_draft(AddValidationSetLibraryEntry {
                kind: AddValidationSetLibraryEntryKind::GlobalRule,
                index: 0,
            })
        );
        assert_eq!(
            page.draft_global_rule_entries(),
            vec![
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 0,
                },
                AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 1,
                },
            ]
        );
        assert_eq!(
            result.focus_intent,
            Some(crate::focus_manager::register_page_and_enter_section(
                page.focus_targets(),
                ADD_VALIDATION_SET_SETS_SECTION,
                2,
                0,
            ))
        );
    }

    #[test]
    fn private_rules_are_listed_before_global_rules_in_draft() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "global-required".to_string(),
                description: None,
                validation: None,
            }]);
        page.state.rule_items = vec![common::proto::komp_ac::table_validation::ValidationSetRuleItem {
            position: 0,
            name: Some("private-required".to_string()),
            description: None,
            source: Some(
                common::proto::komp_ac::table_validation::validation_set_rule_item::Source::InlineValidation(
                    common::proto::komp_ac::table_validation::FieldValidation {
                        data_key: String::new(),
                        limits: None,
                        pattern: None,
                        allowed_values: None,
                        external_validation_enabled: false,
                        mask: None,
                        required: true,
                        locked: false,
                    },
                ),
            ),
        }];
        page.new_set_draft_active = true;

        assert_eq!(
            page.draft_rule_entries(),
            vec![
                AddValidationSetDraftRuleEntry::PrivateRule { rule_item_index: 0 },
                AddValidationSetDraftRuleEntry::GlobalRule(AddValidationSetLibraryEntry {
                    kind: AddValidationSetLibraryEntryKind::GlobalRule,
                    index: 0,
                }),
            ]
        );
    }

    #[test]
    fn selecting_private_rule_keeps_remove_rule_hidden() {
        let mut page = AddValidationSetPageState::default();
        page.state.rule_items = vec![common::proto::komp_ac::table_validation::ValidationSetRuleItem {
            position: 0,
            name: Some("private-required".to_string()),
            description: None,
            source: Some(
                common::proto::komp_ac::table_validation::validation_set_rule_item::Source::InlineValidation(
                    common::proto::komp_ac::table_validation::FieldValidation {
                        data_key: String::new(),
                        limits: None,
                        pattern: None,
                        allowed_values: None,
                        external_validation_enabled: false,
                        mask: None,
                        required: true,
                        locked: false,
                    },
                ),
            ),
        }];
        page.new_set_draft_active = true;

        page.handle_action(
            &build_app_state(),
            &FocusTarget::SectionItem {
                section: ADD_VALIDATION_SET_SETS_SECTION,
                item: 0,
            },
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .expect("selecting private rule should succeed");

        assert_eq!(page.selected_draft_rule_index, None);
        assert!(!page.is_private_rule_selected(0));
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );

        page.handle_action(
            &build_app_state(),
            &FocusTarget::SectionItem {
                section: ADD_VALIDATION_SET_SETS_SECTION,
                item: 0,
            },
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .expect("selecting private rule again should succeed");

        assert!(page.is_private_rule_selected(0));
    }

    #[test]
    fn save_drops_deselected_private_rules() {
        let mut page = AddValidationSetPageState::default();
        page.state.set_name_input = "new-set".to_string();
        page.state.rule_items = vec![
            common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some("private-a".to_string()),
                description: None,
                source: Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::InlineValidation(
                        common::proto::komp_ac::table_validation::FieldValidation {
                            data_key: String::new(),
                            limits: None,
                            pattern: None,
                            allowed_values: None,
                            external_validation_enabled: false,
                            mask: None,
                            required: true,
                            locked: false,
                        },
                    ),
                ),
            },
            common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                position: 1,
                name: Some("private-b".to_string()),
                description: None,
                source: Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::InlineValidation(
                        common::proto::komp_ac::table_validation::FieldValidation {
                            data_key: String::new(),
                            limits: None,
                            pattern: None,
                            allowed_values: None,
                            external_validation_enabled: false,
                            mask: None,
                            required: true,
                            locked: false,
                        },
                    ),
                ),
            },
        ];
        page.new_set_draft_active = true;
        page.sync_editor_from_state();

        page.handle_action(
            &build_app_state(),
            &FocusTarget::SectionItem {
                section: ADD_VALIDATION_SET_SETS_SECTION,
                item: 0,
            },
            &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
        )
        .expect("deselecting private rule should succeed");

        let result = page
            .validate_for_save()
            .expect("save validation should succeed");
        let Some(AppAction::TriggerSaveValidationSet { draft }) = result else {
            panic!("expected save action");
        };

        assert_eq!(draft.rule_items.len(), 1);
        assert_eq!(draft.rule_items[0].name.as_deref(), Some("private-b"));
        assert!(draft.deselected_private_rule_keys.is_empty());
    }

    #[test]
    fn hidden_remove_rule_button_does_not_change_draft() {
        let mut page = AddValidationSetPageState::default();
        page.new_set_draft_active = true;
        page.state.set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: None,
                validation: None,
            },
            ValidationRuleDefinition {
                id: Some(1),
                name: "max-8".to_string(),
                description: None,
                validation: None,
            },
        ]);
        page.state.rule_items = vec![
            common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some("required".to_string()),
                description: None,
                source: Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        "required".to_string(),
                    ),
                ),
            },
            common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                position: 1,
                name: Some("max-8".to_string()),
                description: None,
                source: Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        "max-8".to_string(),
                    ),
                ),
            },
        ];
        page.draft_rule_list_state.select(Some(0));
        page.selected_draft_rule_index = Some(0);

        let result = page
            .handle_button(AddValidationSetButton::AddGlobalRule.index())
            .expect("hidden remove rule button should be ignored");

        assert_eq!(page.state.rule_items.len(), 2);
        assert_eq!(page.selected_draft_rule_index, Some(0));
        assert!(
            !page
                .visible_buttons()
                .contains(&AddValidationSetButton::AddGlobalRule)
        );
        assert!(result.focus_intent.is_none());
    }

    #[test]
    fn remove_button_confirms_checked_validation_set_delete() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::ValidationSet,
            index: 0,
        });

        let result = page
            .handle_button(AddValidationSetButton::Remove.index())
            .expect("remove should succeed");

        assert_eq!(page.state.validation_sets.len(), 1);
        assert_eq!(page.state.validation_set_names, vec!["base"]);
        let Some(AppAction::ConfirmDeleteValidationSetLibraryItems { targets }) = result.app_action
        else {
            panic!("expected confirm delete validation set action");
        };
        assert_eq!(
            targets,
            vec![AddValidationSetDeleteTarget::ValidationSet {
                name: "base".to_string()
            }]
        );
    }

    #[test]
    fn remove_button_does_not_delete_focused_unchecked_library_item() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.apply_library_entry_by_position(0);

        let result = page
            .handle_button(AddValidationSetButton::Remove.index())
            .expect("remove should succeed");

        assert_eq!(page.state.validation_sets.len(), 1);
        let Some(AppAction::ShowDialog { .. }) = result.app_action else {
            panic!("expected remove error dialog");
        };
    }

    #[test]
    fn remove_button_confirms_all_checked_library_item_deletes() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_validation_sets(vec![ValidationSetDefinition {
                name: "base".to_string(),
                description: None,
                rule_items: Vec::new(),
                resolved_validation: None,
            }]);
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: None,
                validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::ValidationSet,
            index: 0,
        });
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });

        let result = page
            .handle_button(AddValidationSetButton::Remove.index())
            .expect("remove should succeed");

        assert_eq!(page.state.validation_sets.len(), 1);
        assert_eq!(page.state.reusable_rules.len(), 1);
        let Some(AppAction::ConfirmDeleteValidationSetLibraryItems { targets }) = result.app_action
        else {
            panic!("expected confirm delete library items action");
        };
        assert_eq!(
            targets,
            vec![
                AddValidationSetDeleteTarget::ValidationSet {
                    name: "base".to_string()
                },
                AddValidationSetDeleteTarget::GlobalRule {
                    name: "required".to_string()
                },
            ]
        );
    }

    #[test]
    fn remove_button_confirms_checked_global_rule_delete() {
        let mut page = AddValidationSetPageState::default();
        page.state
            .set_reusable_rules(vec![ValidationRuleDefinition {
                id: Some(0),
                name: "required".to_string(),
                description: None,
                validation: None,
            }]);
        page.toggle_library_entry(AddValidationSetLibraryEntry {
            kind: AddValidationSetLibraryEntryKind::GlobalRule,
            index: 0,
        });

        let result = page
            .handle_button(AddValidationSetButton::Remove.index())
            .expect("remove should succeed");

        assert_eq!(page.state.reusable_rules.len(), 1);
        assert_eq!(page.state.reusable_rule_names, vec!["required"]);
        let Some(AppAction::ConfirmDeleteValidationSetLibraryItems { targets }) = result.app_action
        else {
            panic!("expected confirm delete validation rule action");
        };
        assert_eq!(
            targets,
            vec![AddValidationSetDeleteTarget::GlobalRule {
                name: "required".to_string()
            }]
        );
    }

    #[test]
    fn save_rejects_conflicting_singleton_rules() {
        let mut page = AddValidationSetPageState::default();
        page.state.set_name_input = "draft".to_string();
        page.state.set_reusable_rules(vec![
            ValidationRuleDefinition {
                id: Some(1),
                name: "min-2".to_string(),
                description: None,
                validation: Some(common::proto::komp_ac::table_validation::FieldValidation {
                    data_key: String::new(),
                    limits: Some(common::proto::komp_ac::table_validation::CharacterLimits {
                        min: 2,
                        max: 8,
                        warn_at: None,
                        count_mode: 0,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: false,
                    locked: false,
                }),
            },
            ValidationRuleDefinition {
                id: Some(2),
                name: "min-4".to_string(),
                description: None,
                validation: Some(common::proto::komp_ac::table_validation::FieldValidation {
                    data_key: String::new(),
                    limits: Some(common::proto::komp_ac::table_validation::CharacterLimits {
                        min: 4,
                        max: 10,
                        warn_at: None,
                        count_mode: 0,
                    }),
                    pattern: None,
                    allowed_values: None,
                    external_validation_enabled: false,
                    mask: None,
                    required: false,
                    locked: false,
                }),
            },
        ]);
        page.state.rule_items = vec![
            common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                position: 0,
                name: Some("min-2".to_string()),
                description: None,
                source: Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        "min-2".to_string(),
                    ),
                ),
            },
            common::proto::komp_ac::table_validation::ValidationSetRuleItem {
                position: 1,
                name: Some("min-4".to_string()),
                description: None,
                source: Some(
                    common::proto::komp_ac::table_validation::validation_set_rule_item::Source::GlobalRuleName(
                        "min-4".to_string(),
                    ),
                ),
            },
        ];
        page.sync_editor_from_state();

        let result = page
            .validate_for_save()
            .expect("save validation should succeed");
        let Some(AppAction::ShowDialog { message, .. }) = result else {
            panic!("expected save collision dialog");
        };

        assert!(message.contains("conflicting rules"));
        assert!(message.contains("character_limits"));
    }
}
