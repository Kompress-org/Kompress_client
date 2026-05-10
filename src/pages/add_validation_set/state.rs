use crate::action_engine::canvas_action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusQuery, FocusTarget, Focusable, PageFocusBuilder};
use crate::picker::{PickerData, PickerEntry, PickerField, PickerScope};
use crate::pages::add_validation_set::data::AddValidationSetState;
use crate::pages::add_validation_set::logic::{
    build_current_rule_item, format_set_preview_text, SaveValidationSetDraft,
};
use crate::ui::handlers::context::DialogPurpose;
use canvas::{AppMode, FormEditor};
use ratatui::widgets::ListState;
use std::collections::BTreeSet;

define_buttons!(AddValidationSetButton {
    NewSet,
    SaveSet,
    AddGlobalRule,
    PrivateRule,
    GlobalRule,
    Cancel
});

pub const ADD_VALIDATION_SET_SETS_SECTION: usize = 0;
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

#[derive(Debug)]
pub struct AddValidationSetPageState {
    pub state: AddValidationSetState,
    pub editor: FormEditor<AddValidationSetState>,
    pub library_list_state: ListState,
    pub selected_library_entries: BTreeSet<AddValidationSetLibrarySelection>,
}

impl Default for AddValidationSetPageState {
    fn default() -> Self {
        let state = AddValidationSetState::default();
        let editor = FormEditor::new(state.clone());
        Self {
            state,
            editor,
            library_list_state: ListState::default(),
            selected_library_entries: BTreeSet::new(),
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
            selected_library_entries: BTreeSet::new(),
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
    ) -> canvas::keymap::KeyEventOutcome {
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
                if *item < self.library_entries().len() {
                    self.library_list_state.select(Some(*item));
                }
            }
            _ => {}
        }
    }

    pub fn preview_text(&self) -> String {
        format_set_preview_text(self.editor.data_provider())
    }

    pub fn selected_library_entry_count(&self) -> usize {
        self.selected_library_entries.len()
    }

    pub fn set_library_loaded(&mut self) {
        if self.state.validation_sets.is_empty() && self.state.reusable_rules.is_empty() {
            self.library_list_state.select(None);
        } else if self
            .library_list_state
            .selected()
            .is_some_and(|index| index >= self.library_entries().len())
        {
            self.library_list_state.select(None);
        }
    }

    fn validate_for_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();

        if let Err(error) = SaveValidationSetDraft::try_from(&self.state) {
            return Ok(Some(AppAction::ShowDialog {
                title: "Save Error".to_string(),
                message: error.to_string(),
                buttons: vec!["OK".to_string()],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveValidationSet {
            draft: self.state.clone(),
        }))
    }

    fn append_current_rule_item(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();
        self.state.source_input = "global".to_string();

        let item = match build_current_rule_item(&self.state, self.state.rule_items.len()) {
            Ok(item) => item,
            Err(error) => {
                return Ok(Some(AppAction::ShowDialog {
                    title: "Add Rule Error".to_string(),
                    message: error.to_string(),
                    buttons: vec!["OK".to_string()],
                    purpose: DialogPurpose::LoginFailed,
                }));
            }
        };

        self.state.append_rule_item(item);
        self.sync_editor_from_state();
        Ok(None)
    }

    fn start_new_set(&mut self) {
        self.state.start_new_set();
        self.library_list_state.select(None);
        self.seed_new_set_from_selected_entries();
        self.sync_editor_from_state();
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
        self.sync_editor_from_state();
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

        self.state.validation_sets.get(entry.index).map(|set| set.name.as_str())
    }

    pub fn build_library_picker(&self) -> PickerData {
        let mut picker = PickerData::with_entries(self.library_picker_entries());
        picker.title = Some(ADD_VALIDATION_SET_LIBRARY_PICKER_TITLE.to_string());
        picker.query_placeholder = "Search sets and global rules".to_string();
        picker.empty_preview = "No sets or global rules match this query.".to_string();
        picker.set_scopes(self.library_picker_scopes());
        picker
    }

    pub fn sync_library_picker(&self, picker: &mut PickerData) {
        picker.title = Some(ADD_VALIDATION_SET_LIBRARY_PICKER_TITLE.to_string());
        picker.query_placeholder = "Search sets and global rules".to_string();
        picker.empty_preview = "No sets or global rules match this query.".to_string();
        picker.set_scopes(self.library_picker_scopes());
        picker.set_entries(self.library_picker_entries());
    }

    fn library_picker_scopes(&self) -> Vec<PickerScope> {
        vec![
            PickerScope::new(
                "set",
                "Validation Set",
                vec![ADD_VALIDATION_SET_LIBRARY_PICKER_SET_FIELD.to_string()],
            )
            .with_aliases(["sets"])
            .with_completion_key(ADD_VALIDATION_SET_LIBRARY_PICKER_SET_FIELD),
            PickerScope::new(
                "rule",
                "Global Rule",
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
                            "Validation set".to_string(),
                            format!("{} rules", set.rule_items.len()),
                            if description.trim().is_empty() {
                                "No description".to_string()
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
                        PickerField::new("details", format!("{} rules", set.rule_items.len())),
                        PickerField::new("description", description),
                    ]),
                )
            }
            AddValidationSetLibraryEntryKind::GlobalRule => {
                let rule = self.state.reusable_rules.get(entry.index)?;
                let raw_description = rule.description.clone().unwrap_or_default();
                let description = if raw_description.trim().is_empty() {
                    "No description".to_string()
                } else {
                    raw_description.clone()
                };
                Some(
                    PickerEntry::new(
                        rule.name.clone(),
                        vec!["Global rule".to_string(), description.clone()],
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
            AddValidationSetLibraryEntryKind::ValidationSet => self
                .state
                .validation_sets
                .get(entry.index)
                .map(|set| AddValidationSetLibrarySelection {
                    kind: entry.kind,
                    name: set.name.clone(),
                }),
            AddValidationSetLibraryEntryKind::GlobalRule => self
                .state
                .reusable_rules
                .get(entry.index)
                .map(|rule| AddValidationSetLibrarySelection {
                    kind: entry.kind,
                    name: rule.name.clone(),
                }),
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
                crate::action_engine::canvas_action::KeybindActionCommand::PickerToggle,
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
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select)) => {
                if self.editor.is_suggestions_active() {
                    let _ = self.editor.apply_suggestion();
                } else if matches!(focus, FocusTarget::Picker) {
                    return Ok(PageActionResult::app(
                        AppAction::SelectAddValidationSetLibrarySearchResult,
                    ));
                } else if let FocusTarget::Section(section) = focus {
                    let item_count = match *section {
                        ADD_VALIDATION_SET_SETS_SECTION => self.library_item_count(),
                        _ => 0,
                    };
                    if item_count > 0 {
                        return Ok(PageActionResult::focus(
                            crate::focus_manager::FocusIntent::EnterSection { item_count },
                        ));
                    }
                } else if let FocusTarget::SectionItem { section, item } = focus {
                    match *section {
                        ADD_VALIDATION_SET_SETS_SECTION => {
                            if *item < self.library_item_count() {
                                self.toggle_library_entry_by_position(*item);
                            }
                        }
                        _ => {}
                    }
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddValidationSetButton::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            AddValidationSetButton::NewSet => {
                self.start_new_set();
                Ok(PageActionResult::none())
            }
            AddValidationSetButton::SaveSet => self.validate_for_save().map(Into::into),
            AddValidationSetButton::AddGlobalRule => {
                self.append_current_rule_item().map(Into::into)
            }
            AddValidationSetButton::PrivateRule => self.open_private_rule().map(Into::into),
            AddValidationSetButton::GlobalRule => Ok(PageActionResult::app(
                AppAction::OpenAddValidationRule {
                    profile_name: self.state.profile_name.clone(),
                    set_local: false,
                    return_to_set: true,
                },
            )),
            AddValidationSetButton::Cancel => {
                Ok(PageActionResult::app(AppAction::CloseCurrentBuffer))
            }
        }
    }
}

impl Focusable for AddValidationSetPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(ADD_VALIDATION_SET_SETS_SECTION)
            .button(AddValidationSetButton::NewSet.index())
            .button(AddValidationSetButton::SaveSet.index())
            .button(AddValidationSetButton::AddGlobalRule.index())
            .button(AddValidationSetButton::PrivateRule.index())
            .button(AddValidationSetButton::GlobalRule.index())
            .button(AddValidationSetButton::Cancel.index())
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::table_validation::{ValidationRuleDefinition, ValidationSetDefinition};

    #[test]
    fn library_entries_list_sets_before_rules() {
        let mut page = AddValidationSetPageState::default();
        page.state.set_validation_sets(vec![ValidationSetDefinition {
            name: "base".to_string(),
            description: None,
            rule_items: Vec::new(),
            resolved_validation: None,
        }]);
        page.state.set_reusable_rules(vec![ValidationRuleDefinition {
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
        page.state.set_reusable_rules(vec![ValidationRuleDefinition {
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
        page.state.set_validation_sets(vec![ValidationSetDefinition {
            name: "base".to_string(),
            description: None,
            rule_items: Vec::new(),
            resolved_validation: None,
        }]);
        page.state.set_reusable_rules(vec![ValidationRuleDefinition {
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
        page.state.set_reusable_rules(vec![ValidationRuleDefinition {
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
}
