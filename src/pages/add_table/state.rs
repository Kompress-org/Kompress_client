use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusQuery, FocusTarget, Focusable};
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
            Some(FocusTarget::SectionItem { section: 0, item })
                if *item < self.state.columns.len() =>
            {
                let table_selection = if self.state.step == AddTableStep::Columns {
                    self.state.preview_user_column_offset() + *item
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
            Some(FocusTarget::SectionItem { section: 2, item })
                if self.state.step == AddTableStep::Options
                    && *item < self.state.row_display_candidate_count() =>
            {
                let preview_row = if *item == 0 {
                    0
                } else {
                    self.state.preview_user_column_offset() + *item - 1
                };
                self.state.preview_table_state.select(Some(preview_row));
            }
            _ => {}
        }
    }

    fn add_column(&mut self) {
        self.sync_from_editor();
        self.state.add_column_from_inputs();
        self.sync_editor_from_state();
    }

    fn delete_selected_columns(&mut self) -> PageActionResult {
        let outcome = self.state.delete_selected_columns();
        self.sync_editor_from_state();
        match outcome {
            Ok(_) => PageActionResult::none(),
            Err(message) => PageActionResult::app(AppAction::ShowDialog {
                title: crate::tr!("dialog-delete-column-title"),
                message,
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }),
        }
    }

    fn toggle_section_item(&mut self, section: usize, item: usize) {
        self.sync_from_editor();

        match self.state.step {
            AddTableStep::Columns => {
                if section == 0 {
                    self.state.toggle_column_selected(item);
                }
            }
            AddTableStep::Options => match section {
                0 => {
                    if let Some(column) = self.state.columns.get_mut(item) {
                        column.indexed = !column.indexed;
                        self.state.has_unsaved_changes = true;
                    }
                }
                2 => self.state.toggle_row_display_candidate(item),
                _ => {}
            },
        }
        self.sync_editor_from_state();
    }

    fn continue_to_options(&mut self) -> anyhow::Result<PageActionResult> {
        self.sync_from_editor();
        self.state.table_name = self.state.table_name.trim().to_string();

        let profile_name = self.state.effective_profile_name();
        if !self.state.is_global() && let Some(error) =
            validate_identifier(&profile_name, &crate::tr!("field-profile-name"), false)
        {
            return Ok(PageActionResult::app(save_error(error)));
        }
        if let Some(error) = validate_accounting_currency(&self.state) {
            return Ok(PageActionResult::app(save_error(error)));
        }
        if let Some(error) = validate_identifier(
            &self.state.table_name,
            &crate::tr!("field-table-name"),
            true,
        ) {
            return Ok(PageActionResult::app(save_error(error)));
        }
        if self.state.table_name_conflicts() {
            return Ok(PageActionResult::app(save_error(crate::tr!(
                "error-table-name-conflict",
                "table" => self.state.table_name.clone(),
                "profile" => profile_name.clone()
            ))));
        }
        if self.state.columns.is_empty() {
            return Ok(PageActionResult::app(save_error(crate::tr!(
                "error-add-column-first"
            ))));
        }
        for column in &self.state.columns {
            if let Some(error) =
                validate_identifier(&column.name, &crate::tr!("field-column-name"), true)
            {
                return Ok(PageActionResult::app(save_error(error)));
            }
            if let Some(error) = validate_field_type(&self.state, &column.data_type) {
                return Ok(PageActionResult::app(save_error(crate::tr!(
                    "error-column-prefixed",
                    "column" => column.name.clone(),
                    "error" => error
                ))));
            }
        }
        self.state.step = AddTableStep::Options;
        self.sync_editor_from_state();
        Ok(PageActionResult::focus(
            crate::focus_manager::register_page(self.focus_targets()),
        ))
    }

    fn back_to_columns(&mut self) -> PageActionResult {
        self.sync_from_editor();
        self.state.step = AddTableStep::Columns;
        self.sync_editor_from_state();
        PageActionResult::focus(crate::focus_manager::register_page(self.focus_targets()))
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

        if !self.state.is_global() && let Some(error) =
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
    ) -> anyhow::Result<PageActionResult> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.try_save().map(Into::into)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(PageActionResult::app(AppAction::CloseCurrentBuffer))
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                    return Ok(PageActionResult::none());
                }
                if let FocusTarget::Section(section) = focus {
                    let item_count = match section {
                        0 => self.column_count(),
                        1 => self.link_count(),
                        2 if self.state.step == AddTableStep::Options => {
                            self.row_display_candidate_count()
                        }
                        _ => 0,
                    };
                    if item_count == 0 {
                        return Ok(PageActionResult::unhandled());
                    }
                    return Ok(PageActionResult::focus(FocusIntent::EnterSection {
                        item_count,
                    }));
                }
                if let FocusTarget::SectionItem { section, item } = focus {
                    self.toggle_section_item(*section, *item);
                }
                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::unhandled()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddTableButton::from_index(index) else {
            return Ok(PageActionResult::unhandled());
        };

        match button {
            AddTableButton::Save => self.try_save().map(Into::into),
            AddTableButton::Continue => self.continue_to_options(),
            AddTableButton::Back => Ok(self.back_to_columns()),
            AddTableButton::DeleteColumn => Ok(self.delete_selected_columns()),
            AddTableButton::Cancel => Ok(PageActionResult::app(AppAction::CloseCurrentBuffer)),
            AddTableButton::AddColumn => {
                self.add_column();
                Ok(PageActionResult::none())
            }
            AddTableButton::Canvas => Ok(PageActionResult::none()),
        }
    }
}

impl Focusable for AddTablePageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        match self.state.step {
            // Columns step: the input panel (canvas fields) is on screen.
            AddTableStep::Columns => PageFocusBuilder::new()
                .canvas_field_indices(self.editor.navigable_fields())
                .button(AddTableButton::AddColumn.index())
                .section(AddTableSection::Columns as usize)
                .button(AddTableButton::Continue.index())
                .button(AddTableButton::DeleteColumn.index())
                .button(AddTableButton::Cancel.index())
                .build(),
            // Options step: only the columns/relations panes and buttons are
            // rendered — the input panel is gone, so it must not be focusable.
            AddTableStep::Options => PageFocusBuilder::new()
                .section(AddTableSection::Columns as usize)
                .section(AddTableSection::Relations as usize)
                .section(AddTableSection::Preview as usize)
                .button(AddTableButton::Back.index())
                .button(AddTableButton::Save.index())
                .button(AddTableButton::Cancel.index())
                .build(),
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
        && (value == "id"
            || value == "deleted"
            || value == "created_at"
            || value == "row_revision")
    {
        return Some(crate::tr!("error-identifier-reserved-table", "label" => label.to_string()));
    }
    if !reject_table_reserved
        && (value == "public" || value == "information_schema" || value.starts_with("pg_"))
    {
        return Some(crate::tr!("error-profile-name-reserved"));
    }
    None
}

fn validate_field_type(state: &AddTableState, field_type: &str) -> Option<String> {
    let field_type = field_type.to_lowercase();
    if state.supports_column_type(&field_type) {
        return None;
    }

    Some(crate::tr!("error-invalid-field-type", "type" => field_type.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::executor::action::AppAction;
    use common::proto::komp_ac::table_definition::{
        ColumnTypeSpelling, list_column_types_response::ColumnType,
    };
    use tui_pages::canvas::DataProvider;

    fn state_with_server_column_types() -> AddTableState {
        let mut state = AddTableState::default();
        state.available_column_types = [
            "text",
            "boolean",
            "date",
            "time",
            "instant",
            "raw_datetime",
            "phone",
            "iban",
            "email_address",
            "credit_card",
            "gtin_8",
            "gtin_12",
            "gtin_13",
            "gtin_14",
            "money",
            "account",
            "accounting",
            "int",
            "bigint",
        ]
        .into_iter()
        .map(|name| ColumnType {
            name: name.to_string(),
            sql_type: String::new(),
            declarable: true,
            compound: name == "accounting",
            spelling: ColumnTypeSpelling::Bare.into(),
            requires_currency: matches!(name, "money" | "accounting"),
            creation_only: matches!(name, "account" | "accounting"),
            allows_quantity_ledger: matches!(name, "money" | "numeric" | "int" | "bigint"),
            group: String::new(),
            generated_columns: Vec::new(),
        })
        .collect();
        state
    }

    #[test]
    fn new_without_profile_requests_new_profile_name() {
        let page = AddTablePageState::new(String::new());

        assert!(page.state.creating_new_profile);
        assert_eq!(page.state.input_field_count(), 8);
        assert_eq!(page.state.field_name(0), "Scope");
        assert_eq!(page.state.field_name(1), "Profile name");
        assert_eq!(page.state.field_name(2), "Accounting currency");
        assert_eq!(page.state.field_value(2), "EUR");
        assert_eq!(page.state.field_name(3), "Table name");
        assert_eq!(page.state.field_name(4), "Column name");
        assert!(page.state.supports_suggestions(0));
        assert!(page.state.supports_suggestions(1));
        assert!(page.state.supports_suggestions(2));
        assert!(page.state.supports_suggestions(5));
        assert!(page.state.supports_suggestions(10));
        assert!(page.state.supports_suggestions(11));
    }

    #[test]
    fn existing_profile_hides_accounting_currency() {
        let page = AddTablePageState::new("billing".to_string());

        assert_eq!(
            page.state
                .field_visibility(1, tui_pages::canvas::FieldVisibilityContext::new(None)),
            tui_pages::canvas::FieldVisibility::Hidden
        );
    }

    #[test]
    fn new_profile_accounting_currency_must_exist_in_iso_registry() {
        let mut state = AddTableState {
            creating_new_profile: true,
            accounting_currency: "AAA".to_string(),
            ..AddTableState::default()
        };

        assert!(validate_accounting_currency(&state).is_some());

        state.accounting_currency = "eur".to_string();

        assert_eq!(validate_accounting_currency(&state), None);

        state.accounting_currency = " EUR".to_string();

        assert!(validate_accounting_currency(&state).is_some());
    }

    #[test]
    fn field_type_validation_accepts_only_server_canonical_add_table_types() {
        let state = state_with_server_column_types();
        for field_type in [
            "date",
            "time",
            "instant",
            "raw_datetime",
            "phone",
            "iban",
            "email_address",
            "credit_card",
            "gtin_8",
            "gtin_12",
            "gtin_13",
            "gtin_14",
            "account",
            "accounting",
        ] {
            assert_eq!(validate_field_type(&state, field_type), None);
        }

        assert!(validate_field_type(&state, "temporal").is_some());
        assert!(validate_field_type(&state, "gtin").is_some());
        assert!(validate_field_type(&state, "timestamptz").is_some());
        assert!(validate_field_type(&state, "numeric").is_some());
    }

    #[test]
    fn save_requires_profile_name_when_creating_new_profile() {
        let mut page = AddTablePageState::new(String::new());
        page.state.table_name = "invoice".to_string();
        page.state
            .columns
            .push(crate::pages::add_table::data::ColumnDefinition {
                quantity_ledger: false,
                name: "total".to_string(),
                data_type: "int".to_string(),
                indexed: false,
                money_mode: crate::pages::add_table::data::MoneyMode::Exact,
                currency: String::new(),
                selected: false,
            });
        page.sync_editor_from_state();

        let result = page.try_save().unwrap();

        match result {
            Some(AppAction::ShowDialog { title, message, .. }) => {
                // These now resolve through i18n (default English locale).
                assert_eq!(title, crate::tr!("dialog-save-error-title"));
                assert_eq!(message, crate::tr!("error-profile-name-empty"));
            }
            other => panic!("expected profile-name save error, got {:?}", other),
        }
    }

    #[test]
    fn save_uses_entered_profile_name_when_creating_new_profile() {
        let mut page = AddTablePageState::new(String::new());
        page.state.available_column_types = state_with_server_column_types().available_column_types;
        page.state.profile_name_input = "billing".to_string();
        page.state.table_name = "invoice".to_string();
        page.state
            .columns
            .push(crate::pages::add_table::data::ColumnDefinition {
                quantity_ledger: false,
                name: "total".to_string(),
                data_type: "int".to_string(),
                indexed: false,
                money_mode: crate::pages::add_table::data::MoneyMode::Exact,
                currency: String::new(),
                selected: false,
            });
        page.sync_editor_from_state();

        let result = page.try_save().unwrap();

        match result {
            Some(AppAction::TriggerSaveTable { draft }) => {
                assert!(draft.creating_new_profile);
                assert_eq!(draft.profile_name, "billing");
                assert_eq!(draft.accounting_currency, "EUR");
            }
            other => panic!("expected save-table action, got {:?}", other),
        }
    }

    #[test]
    fn continue_blocks_duplicate_table_name() {
        let mut page = AddTablePageState::new("billing".to_string());
        page.state.table_name = "invoice".to_string();
        page.state.existing_profile_tables = vec!["invoice".to_string()];
        page.state
            .columns
            .push(crate::pages::add_table::data::ColumnDefinition {
                quantity_ledger: false,
                name: "total".to_string(),
                data_type: "int".to_string(),
                indexed: false,
                money_mode: crate::pages::add_table::data::MoneyMode::Exact,
                currency: String::new(),
                selected: false,
            });
        page.sync_editor_from_state();

        let result = page.continue_to_options().unwrap();

        // Continue is refused: the page stays on the Columns step ...
        assert_eq!(page.state.step, AddTableStep::Columns);
        // ... and only an informational dialog is produced.
        assert!(matches!(
            result.app_action,
            Some(AppAction::ShowDialog { .. })
        ));
    }
}
