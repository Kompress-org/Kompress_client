use crate::dialog::state::DialogData;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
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

include!("state/core.rs");
include!("state/preview.rs");
include!("state/draft.rs");
include!("state/library.rs");

impl ActionHandler for AddValidationSetPageState {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                crate::interaction::action::KeybindActionCommand::PickerToggle,
            )) => Ok(crate::executor::handler::app(
                AppAction::ToggleAddValidationSetLibrarySearch,
            )),
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.validate_for_save().map(crate::executor::handler::from_action)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer))
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Exit) => {
                if self.new_set_draft_active {
                    Ok(crate::executor::handler::focus(self.request_return_to_library()))
                } else {
                    Ok(PageOutcome::none())
                }
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                } else if matches!(focus, FocusTarget::Overlay(crate::focus_manager::Control::Picker)) {
                    return Ok(crate::executor::handler::app(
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
                                return Ok(crate::executor::handler::focus(
                                    crate::focus_manager::FocusIntent::EnterSection { item_count },
                                ));
                            }
                        }
                        ADD_VALIDATION_SET_PREVIEW_SECTION => {
                            if !self.new_set_draft_active {
                                let item_count = self.selected_preview_rule_item_count();
                                if item_count > 0 {
                                    return Ok(crate::executor::handler::focus(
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
                                        return Ok(crate::executor::handler::focus(
                                            self.refresh_draft_rule_focus_targets(selected_item),
                                        ));
                                    }
                                    Some(AddValidationSetDraftRuleEntry::GlobalRule(entry)) => {
                                        let selected_item = self
                                            .toggle_global_rule_in_draft(entry)
                                            .unwrap_or(*item);
                                        return Ok(crate::executor::handler::focus(
                                            self.refresh_draft_rule_focus_targets(selected_item),
                                        ));
                                    }
                                    None => return Ok(PageOutcome::continue_routing()),
                                }
                            } else if *item < self.library_item_count() {
                                self.toggle_library_entry_by_position(*item);
                            }
                        }
                        ADD_VALIDATION_SET_PREVIEW_SECTION => {}
                        _ => {}
                    }
                }
                Ok(PageOutcome::none())
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::AddValidationSet(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            AddValidationSetButton::NewSet => {
                self.start_new_set();
                Ok(crate::executor::handler::focus(self.confirm_new_set()))
            }
            AddValidationSetButton::SaveSet => self.validate_for_save().map(crate::executor::handler::from_action),
            AddValidationSetButton::AddGlobalRule => {
                if self.new_set_draft_active {
                    Ok(PageOutcome::none())
                } else {
                    self.remove_current_library_seed_selection();
                    Ok(PageOutcome::none())
                }
            }
            AddValidationSetButton::PrivateRule => self.open_private_rule().map(crate::executor::handler::from_action),
            AddValidationSetButton::GlobalRule => {
                Ok(crate::executor::handler::app(AppAction::OpenAddValidationRule {
                    profile_name: self.state.profile_name.clone(),
                    set_local: false,
                    return_to_set: true,
                }))
            }
            AddValidationSetButton::Remove => {
                if self.new_set_draft_active {
                    return Ok(PageOutcome::none());
                }

                let targets = self.selected_delete_targets();
                if targets.is_empty() {
                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("dialog-remove-error-title"),
                        message: crate::tr!("validation-set-no-rule-selected"),
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: DialogPurpose::LoginFailed,
                    }));
                }

                Ok(crate::executor::handler::app(
                    AppAction::ConfirmDeleteValidationSetLibraryItems { targets },
                ))
            }
            AddValidationSetButton::Cancel => {
                if self.new_set_draft_active {
                    Ok(crate::executor::handler::focus(
                        self.discard_new_set_draft_and_return_to_library(),
                    ))
                } else {
                    Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer))
                }
            }
        }
    }
}

impl Focusable for AddValidationSetPageState {
    fn section_item_count(&self, _app_state: &crate::state::app::state::AppState, section: usize) -> usize {
        match section {
            crate::pages::add_validation_set::state::ADD_VALIDATION_SET_SETS_SECTION => {
                if self.new_set_draft_active {
                    self.draft_rule_item_count()
                } else {
                    self.library_item_count()
                }
            }
            crate::pages::add_validation_set::state::ADD_VALIDATION_SET_PREVIEW_SECTION => {
                if self.new_set_draft_active {
                    0
                } else {
                    self.selected_preview_rule_item_count()
                }
            }
            _ => 0,
        }
    }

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
            builder = builder.button(button.into());
        }

        builder.build()
    }
}

#[cfg(test)]
include!("state_tests.rs");
