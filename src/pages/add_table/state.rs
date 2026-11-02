use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::ClientPageSpec;
use crate::focus_manager::FORM_EDITOR;
use crate::focus_manager::{FocusQuery, FocusTarget};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::pages::add_table::data::{AddTableState, AddTableStep};
use crate::ui::handlers::context::DialogPurpose;
use tui_pages::canvas::{AppMode, FormEditor};
use tui_pages::define_buttons;

define_buttons!(AddTableButton {
    Canvas,
    AddColumn,
    Continue,
    Back,
    Save,
    DeleteColumn,
    Cancel
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddTableSection {
    Columns,
    Relations,
    Preview,
}

impl AddTableSection {
    pub const fn id(self) -> tui_pages::SectionId {
        tui_pages::SectionId(self as usize)
    }
}

#[derive(Debug)]
pub struct AddTablePageState {
    pub state: AddTableState,
    pub editor: FormEditor<AddTableState>,
}

impl crate::pages::widgets::PageCanvasWidgets for AddTablePageState {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a crate::state::app::state::AppState,
        _focus: Option<&FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == FORM_EDITOR).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut crate::state::app::state::AppState,
        _focus: Option<&FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == FORM_EDITOR)
            .then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
    }
}

impl Default for AddTablePageState {
    fn default() -> Self {
        let state = AddTableState::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }
}

impl AddTablePageState {
    pub fn new(profile_name: String) -> Self {
        let creating_new_profile = profile_name.is_empty();
        let state = AddTableState {
            scope_input: if profile_name == "global" {
                "global"
            } else {
                "profile"
            }
            .to_string(),
            profile_name,
            creating_new_profile,
            ..AddTableState::default()
        };
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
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
        let outcome = self.editor.handle_key_event(key_event);
        self.sync_from_editor();
        outcome
    }

    pub fn mode(&self) -> AppMode {
        self.editor.mode()
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
    }

    pub fn column_count(&self) -> usize {
        self.state.columns.len()
    }

    /// Links are columns, so the links section is gone; section 1 is empty.
    pub fn link_count(&self) -> usize {
        0
    }

    pub fn row_display_candidate_count(&self) -> usize {
        self.state.row_display_candidate_count()
    }

    pub fn sync_from_focus_query(&mut self, focus_query: &FocusQuery) {
        self.state.column_table_state.select(None);
        self.state.preview_table_state.select(None);
        self.state.link_table_state.select(None);

        match &focus_query.current {
            Some(FocusTarget::SectionItem {
                section: tui_pages::SectionId(0),
                item,
            }) if *item < self.state.columns.len() => {
                let table_selection = if self.state.step == AddTableStep::Columns {
                    self.state.preview_column_row(*item)
                } else {
                    *item
                };
                if self.state.step == AddTableStep::Columns {
                    self.state.preview_table_state.select(Some(table_selection));
                } else {
                    self.state.column_table_state.select(Some(table_selection));
                }
                self.state.focused_column_index = Some(*item);
            }
            Some(FocusTarget::SectionItem {
                section: tui_pages::SectionId(2),
                item,
            }) if self.state.step == AddTableStep::Options
                && *item < self.state.row_display_candidate_count() =>
            {
                let preview_row = if *item == 0 {
                    0
                } else {
                    self.state.preview_column_row(*item - 1)
                };
                self.state.preview_table_state.select(Some(preview_row));
            }
            _ => {}
        }
    }

    fn add_column(&mut self) -> Option<String> {
        self.sync_from_editor();
        let previous_count = self.state.columns.len();
        let message = self.state.add_column_from_inputs();
        self.sync_editor_from_state();
        if self.state.columns.len() == previous_count { message } else { None }
    }

    fn delete_selected_columns(&mut self) -> PageOutcome {
        let outcome = self.state.delete_selected_columns();
        self.sync_editor_from_state();
        match outcome {
            Ok(_) => PageOutcome::none(),
            Err(message) => crate::executor::handler::app(AppAction::ShowDialog {
                title: crate::tr!("dialog-delete-column-title"),
                message,
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }),
        }
    }

    fn toggle_section_item(&mut self, section: tui_pages::SectionId, item: usize) {
        self.sync_from_editor();

        match self.state.step {
            AddTableStep::Columns => {
                if section == AddTableSection::Columns.id() {
                    self.state.toggle_column_selected(item);
                }
            }
            AddTableStep::Options => match section {
                section if section == AddTableSection::Columns.id() => {
                    if let Some(column) = self.state.columns.get_mut(item) {
                        column.indexed = !column.indexed;
                        self.state.has_unsaved_changes = true;
                    }
                }
                section if section == AddTableSection::Preview.id() => {
                    self.state.toggle_row_display_candidate(item)
                }
                _ => {}
            },
        }
        self.sync_editor_from_state();
    }

    fn continue_to_options(&mut self) -> anyhow::Result<PageOutcome> {
        self.sync_from_editor();
        self.state.table_name = self.state.table_name.trim().to_string();

        let profile_name = self.state.effective_profile_name();
        if !self.state.is_global()
            && let Some(error) =
                validate_identifier(&profile_name, &crate::tr!("field-profile-name"), false)
        {
            return Ok(crate::executor::handler::app(save_error(error)));
        }
        if let Some(error) = validate_accounting_currency(&self.state) {
            return Ok(crate::executor::handler::app(save_error(error)));
        }
        if let Some(error) = validate_identifier(
            &self.state.table_name,
            &crate::tr!("field-table-name"),
            true,
        ) {
            return Ok(crate::executor::handler::app(save_error(error)));
        }
        if self.state.table_name_conflicts() {
            return Ok(crate::executor::handler::app(save_error(crate::tr!(
                "error-table-name-conflict",
                "table" => self.state.table_name.clone(),
                "profile" => profile_name.clone()
            ))));
        }
        if self.state.columns.is_empty() {
            return Ok(crate::executor::handler::app(save_error(crate::tr!(
                "error-add-column-first"
            ))));
        }
        for column in &self.state.columns {
            if let Some(error) =
                validate_identifier(&column.name, &crate::tr!("field-column-name"), true)
            {
                return Ok(crate::executor::handler::app(save_error(error)));
            }
            if let Some(error) = validate_field_type(&self.state, &column.data_type) {
                return Ok(crate::executor::handler::app(save_error(crate::tr!(
                    "error-column-prefixed",
                    "column" => column.name.clone(),
                    "error" => error
                ))));
            }
        }
        self.state.step = AddTableStep::Options;
        self.sync_editor_from_state();
        Ok(crate::executor::handler::focus(
            crate::focus_manager::register_page(self.page_spec()),
        ))
    }

    fn back_to_columns(&mut self) -> PageOutcome {
        self.sync_from_editor();
        self.state.step = AddTableStep::Columns;
        self.sync_editor_from_state();
        crate::executor::handler::focus(crate::focus_manager::register_page(self.page_spec()))
    }

    fn try_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();

        let profile_name = self.state.effective_profile_name();
        if !self.state.is_global() && self.state.creating_new_profile && profile_name.is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: crate::tr!("error-profile-name-empty"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        self.state.table_name = self.state.table_name.trim().to_string();
        self.sync_editor_from_state();

        if !self.state.is_global()
            && let Some(error) =
                validate_identifier(&profile_name, &crate::tr!("field-profile-name"), false)
        {
            return Ok(Some(save_error(error)));
        }
        if let Some(error) = validate_accounting_currency(&self.state) {
            return Ok(Some(save_error(error)));
        }

        if let Some(error) = validate_identifier(
            &self.state.table_name,
            &crate::tr!("field-table-name"),
            true,
        ) {
            return Ok(Some(save_error(error)));
        }

        if self.state.table_name_conflicts() {
            return Ok(Some(save_error(crate::tr!(
                "error-table-name-conflict",
                "table" => self.state.table_name.clone(),
                "profile" => profile_name.clone()
            ))));
        }

        if self.state.table_name.is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: crate::tr!("error-cannot-save-table-name-empty"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.state.columns.is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: crate::tr!("error-cannot-save-no-columns"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        for column in &self.state.columns {
            if let Some(error) =
                validate_identifier(&column.name, &crate::tr!("field-column-name"), true)
            {
                return Ok(Some(save_error(error)));
            }
            if let Some(error) = validate_field_type(&self.state, &column.data_type) {
                return Ok(Some(save_error(crate::tr!(
                    "error-column-prefixed",
                    "column" => column.name.clone(),
                    "error" => error
                ))));
            }
        }
        let mut draft = self.state.clone();
        draft.profile_name = profile_name;
        Ok(Some(AppAction::TriggerSaveTable { draft }))
    }
}

impl ActionHandler for AddTablePageState {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.try_save().map(crate::executor::handler::from_action)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer))
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                    return Ok(PageOutcome::none());
                }
                if matches!(focus, FocusTarget::Section(_)) {
                    return Ok(PageOutcome::continue_routing());
                }
                if let FocusTarget::SectionItem { section, item } = focus {
                    self.toggle_section_item(*section, *item);
                }
                Ok(PageOutcome::none())
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::AddTable(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            AddTableButton::Save => self.try_save().map(crate::executor::handler::from_action),
            AddTableButton::Continue => self.continue_to_options(),
            AddTableButton::Back => Ok(self.back_to_columns()),
            AddTableButton::DeleteColumn => Ok(self.delete_selected_columns()),
            AddTableButton::Cancel => {
                Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer))
            }
            AddTableButton::AddColumn => {
                let message = self.add_column();
                Ok(match message {
                    Some(message) => crate::executor::handler::app(AppAction::ShowDialog {
                        title: crate::tr!("add-table-title"),
                        message,
                        buttons: vec![crate::tr!("common-ok")],
                        purpose: DialogPurpose::LoginFailed,
                    }),
                    None => PageOutcome::none(),
                })
            }
            AddTableButton::Canvas => Ok(PageOutcome::none()),
        }
    }
}

impl AddTablePageState {
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        match self.state.step {
            // Columns step: the input panel (canvas fields) is on screen.
            AddTableStep::Columns => ClientPageSpec::new()
                .target(FocusTarget::Component(FORM_EDITOR))
                .button(
                    AddTableButton::AddColumn.into(),
                    ResolvedAction::Activate(AddTableButton::AddColumn.into()),
                )
                .section(AddTableSection::Columns.id(), self.column_count())
                .button(
                    AddTableButton::Continue.into(),
                    ResolvedAction::Activate(AddTableButton::Continue.into()),
                )
                .button(
                    AddTableButton::DeleteColumn.into(),
                    ResolvedAction::Activate(AddTableButton::DeleteColumn.into()),
                )
                .button(
                    AddTableButton::Cancel.into(),
                    ResolvedAction::Activate(AddTableButton::Cancel.into()),
                ),
            // Options step: only the columns/relations panes and buttons are
            // rendered — the input panel is gone, so it must not be focusable.
            AddTableStep::Options => ClientPageSpec::new()
                .section(AddTableSection::Columns.id(), self.column_count())
                .section(AddTableSection::Relations.id(), self.link_count())
                .section(
                    AddTableSection::Preview.id(),
                    self.row_display_candidate_count(),
                )
                .button(
                    AddTableButton::Back.into(),
                    ResolvedAction::Activate(AddTableButton::Back.into()),
                )
                .button(
                    AddTableButton::Save.into(),
                    ResolvedAction::Activate(AddTableButton::Save.into()),
                )
                .button(
                    AddTableButton::Cancel.into(),
                    ResolvedAction::Activate(AddTableButton::Cancel.into()),
                ),
        }
    }
}

fn validate_accounting_currency(state: &AddTableState) -> Option<String> {
    if !state.creating_new_profile || state.is_global() {
        return None;
    }

    let currency = state.accounting_currency.to_ascii_uppercase();
    if rusty_money::iso::find(&currency).is_none() {
        return Some("Accounting currency must be a three-letter ISO-4217 code".to_string());
    }
    None
}

fn save_error(message: String) -> AppAction {
    AppAction::ShowDialog {
        title: crate::tr!("dialog-save-error-title"),
        message,
        buttons: vec![crate::tr!("common-ok")],
        purpose: DialogPurpose::LoginFailed,
    }
}

fn validate_identifier(value: &str, label: &str, reject_table_reserved: bool) -> Option<String> {
    if value.is_empty() {
        return Some(crate::tr!("error-identifier-empty", "label" => label.to_string()));
    }
    if value != value.trim() {
        return Some(crate::tr!("error-identifier-whitespace", "label" => label.to_string()));
    }
    if value.starts_with('_') {
        return Some(crate::tr!("error-identifier-underscore", "label" => label.to_string()));
    }
    if value.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return Some(crate::tr!("error-identifier-number", "label" => label.to_string()));
    }
    if value.len() > 63 {
        return Some(crate::tr!("error-identifier-too-long", "label" => label.to_string()));
    }
    if value
        .chars()
        .any(|c| !c.is_ascii_lowercase() && !c.is_ascii_digit() && c != '_')
    {
        return Some(crate::tr!("error-identifier-charset", "label" => label.to_string()));
    }
    if reject_table_reserved
        && (value == "id" || value == "deleted" || value == "created_at" || value == "row_revision")
    {
        return Some(crate::tr!("error-identifier-reserved-table", "label" => label.to_string()));
    }
    if !reject_table_reserved
        && (value == "global"
            || value == "public"
            || value == "information_schema"
            || value.starts_with("pg_"))
    {
        return Some(crate::tr!("error-profile-name-reserved"));
    }
    None
}

fn validate_field_type(state: &AddTableState, field_type: &str) -> Option<String> {
    if super::data::parse_projection_type(field_type).is_none() {
        if common::field_type::FieldType::parse(field_type).is_err() {
            return Some(crate::tr!("error-invalid-field-type", "type" => field_type.to_string()));
        }
    }
    let field_type = field_type.to_string();
    if state.supports_column_type(&field_type) {
        return None;
    }

    Some(crate::tr!("error-invalid-field-type", "type" => field_type.clone()))
}

#[cfg(test)]
include!("state_tests.rs");
