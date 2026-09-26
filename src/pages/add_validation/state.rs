use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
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

include!("state/core.rs");
include!("state/library.rs");
include!("state/save.rs");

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
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                crate::interaction::action::KeybindActionCommand::PickerToggle,
            )) => Ok(crate::executor::handler::app(
                AppAction::ToggleAddValidationLibrarySearch,
            )),
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.validate_for_save().map(crate::executor::handler::from_action)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer))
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
                    return Ok(crate::executor::handler::focus(FocusIntent::LeaveSection));
                }

                Ok(PageOutcome::none())
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                } else if matches!(focus, FocusTarget::Overlay(crate::focus_manager::Control::Picker)) {
                    return Ok(crate::executor::handler::app(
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
                            return Ok(crate::executor::handler::focus(
                                crate::focus_manager::register_page_and_enter_section(
                                    self.focus_targets(),
                                    *section,
                                    item_count,
                                    self.selected_column_index().unwrap_or(0),
                                ),
                            ));
                        }
                        return Ok(crate::executor::handler::focus(FocusIntent::EnterSection {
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
                                    return Ok(crate::executor::handler::app(AppAction::ShowDialog {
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
                Ok(PageOutcome::none())
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::AddValidation(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            AddValidationButton::Save => self.validate_for_save().map(crate::executor::handler::from_action),
            AddValidationButton::Remove => self.remove_selected_validation().map(crate::executor::handler::from_action),
            AddValidationButton::Cancel => Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer)),
        }
    }
}

impl Focusable for AddValidationPageState {
    fn section_item_count(&self, _app_state: &crate::state::app::state::AppState, section: usize) -> usize {
        match section {
            crate::pages::add_validation::state::ADD_VALIDATION_COLUMNS_SECTION => {
                self.state.table_columns.len()
            }
            crate::pages::add_validation::state::ADD_VALIDATION_LIBRARY_SECTION => {
                self.library_item_count()
            }
            crate::pages::add_validation::state::ADD_VALIDATION_PREVIEW_SECTION => {
                self.selected_preview_rule_item_count()
            }
            _ => 0,
        }
    }

    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(ADD_VALIDATION_COLUMNS_SECTION)
            .section(ADD_VALIDATION_LIBRARY_SECTION)
            .section(ADD_VALIDATION_PREVIEW_SECTION)
            .button(AddValidationButton::Save.into())
            .button(AddValidationButton::Remove.into())
            .button(AddValidationButton::Cancel.into())
            .build()
    }
}

#[cfg(test)]
include!("state_tests.rs");
