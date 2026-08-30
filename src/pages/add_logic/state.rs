use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::pages::add_logic::data::{AddLogicScriptProvider, AddLogicState};
use crate::picker::{
    AddLogicPickerState, ClientPickerExt, PickerData, PickerEntry, PickerField, PickerScope,
    client_field_weights,
    query::{
        PickerCommandArgument, PickerCommandQuery, PickerCommandSpec,
        parse_picker_command_query_with_specs,
    },
};
use crate::ui::handlers::context::DialogPurpose;
use std::fmt;
use tui_pages::canvas::{AppMode, BoundaryExit, DataProvider, FormEditor, TextAreaState};
use tui_pages::define_buttons;

define_buttons!(AddLogicButton { Save, Cancel });

pub(crate) const SCRIPT_PREVIEW_FIELD_INDEX: usize = AddLogicState::INPUT_FIELD_COUNT;
pub const ADD_LOGIC_PICKER_KIND: &str = "add_logic_reference";
pub const ADD_LOGIC_PICKER_TABLE_KIND: &str = "add_logic_table";
pub const ADD_LOGIC_PICKER_REFERENCE_FIELD: &str = "reference";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddLogicSection {
    ScriptPreview,
}

pub struct AddLogicPageState {
    pub state: AddLogicState,
    pub editor: FormEditor<AddLogicState>,
    pub script_editor: TextAreaState<AddLogicScriptProvider>,
    pub script_editor_fullscreen: bool,
}

impl crate::pages::widgets::PageCanvasWidgets for AddLogicPageState {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a crate::state::app::state::AppState,
        focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0 && !self.is_script_editor_focus(focus))
            .then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut crate::state::app::state::AppState,
        focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0 && !self.is_script_editor_focus(focus))
            .then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_textarea_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&dyn tui_pages::canvas::CanvasTextAreaHost> {
        (focus_index == SCRIPT_PREVIEW_FIELD_INDEX && self.is_script_editor_focus(focus))
            .then_some(&self.script_editor as &dyn tui_pages::canvas::CanvasTextAreaHost)
    }

    fn canvas_textarea(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&mut dyn tui_pages::canvas::CanvasTextAreaHost> {
        (focus_index == SCRIPT_PREVIEW_FIELD_INDEX && self.is_script_editor_focus(focus))
            .then_some(&mut self.script_editor as &mut dyn tui_pages::canvas::CanvasTextAreaHost)
    }

    fn canvas_textarea_entered_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&bool> {
        (focus_index == SCRIPT_PREVIEW_FIELD_INDEX && self.is_script_editor_focus(focus))
            .then_some(&self.script_editor_fullscreen)
    }

    fn canvas_textarea_entered(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&mut bool> {
        (focus_index == SCRIPT_PREVIEW_FIELD_INDEX && self.is_script_editor_focus(focus))
            .then_some(&mut self.script_editor_fullscreen)
    }

    fn handle_canvas_action(
        &mut self,
        app_state: &mut crate::state::app::state::AppState,
        _grpc: &mut crate::services::grpc_client::GrpcClient,
        focus: Option<&FocusTarget>,
        action: &tui_pages::canvas::CanvasAction,
    ) -> crate::pages::widgets::PageCanvasOutcome {
        let Some(editor) = self.canvas_form_editor(app_state, focus, 0) else {
            return crate::pages::widgets::PageCanvasOutcome::Unhandled;
        };
        let outcome = editor.dispatch_canvas_action(action.clone());
        crate::pages::widgets::PageCanvasOutcome::Handled(
            crate::pages::add_logic::logic::focus_intent_from_canvas_dispatch(
                self, focus, outcome,
            ),
        )
    }
}

fn parse_add_logic_picker_command_query(query: &str) -> PickerCommandQuery {
    parse_picker_command_query_with_specs(
        query,
        &[
            PickerCommandSpec::new("table", PickerCommandArgument::Required),
            PickerCommandSpec::new("column", PickerCommandArgument::Required).with_aliases(["col"]),
            PickerCommandSpec::new("via", PickerCommandArgument::Required),
            PickerCommandSpec::new("kind", PickerCommandArgument::Required),
        ],
    )
}

impl Default for AddLogicPageState {
    fn default() -> Self {
        let state = AddLogicState::default();
        let editor = FormEditor::new(state.clone());
        let script_editor = Self::build_script_editor(&state);
        Self {
            state,
            editor,
            script_editor,
            script_editor_fullscreen: false,
        }
    }
}

impl AddLogicPageState {
    pub fn new(
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    ) -> Self {
        let state = AddLogicState {
            profile_name,
            selected_table_id: Some(table_id),
            selected_table_name: Some(table_name),
            target_column,
            ..AddLogicState::default()
        };
        let editor = FormEditor::new(state.clone());
        let script_editor = Self::build_script_editor(&state);
        Self {
            state,
            editor,
            script_editor,
            script_editor_fullscreen: false,
        }
    }

    fn build_script_editor(state: &AddLogicState) -> TextAreaState<AddLogicScriptProvider> {
        let mut provider = AddLogicScriptProvider::from_text(state.script_content.clone());
        provider.sync_context(
            state.selected_table_name.clone(),
            state.linked_table_names.clone(),
            state.available_table_names.clone(),
            state.table_relationships.clone(),
            state.table_columns_by_table.clone(),
            state.table_column_types_by_table.clone(),
        );

        let mut editor = TextAreaState::with_provider(provider);
        editor.set_placeholder(
            "Write Steel script with @column, @add(link.column amount), or @sub(link.column amount)",
        );
        editor.use_wrap();
        editor.set_wrap_indent_cols(4);
        editor
    }

    pub(crate) fn sync_script_editor_context_from_state(&mut self) {
        self.script_editor.data_provider_mut().sync_context(
            self.state.selected_table_name.clone(),
            self.state.linked_table_names.clone(),
            self.state.available_table_names.clone(),
            self.state.table_relationships.clone(),
            self.state.table_columns_by_table.clone(),
            self.state.table_column_types_by_table.clone(),
        );
    }

    pub fn sync_from_editor(&mut self) {
        self.state = self.editor.data_provider().clone();
        self.sync_script_content();
        self.sync_script_editor_context_from_state();
    }

    pub fn sync_editor_from_state(&mut self) {
        *self.editor.data_provider_mut() = self.state.clone();
        self.script_editor
            .set_text(self.state.script_content.clone());
        self.sync_script_editor_context_from_state();
    }

    fn sync_script_content(&mut self) {
        self.state.script_content = self.script_editor.text();
    }

    fn mark_script_changed(&mut self) {
        self.sync_script_content();
        self.state.has_unsaved_changes = true;
    }

    fn char_to_byte_idx(text: &str, char_idx: usize) -> usize {
        text.char_indices()
            .nth(char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or(text.len())
    }

    fn reference_insert_text(line: &str, cursor: usize, reference: &str) -> String {
        let chars = line.chars().collect::<Vec<_>>();
        let cursor = cursor.min(chars.len());
        let previous = cursor.checked_sub(1).and_then(|index| chars.get(index));
        let next = chars.get(cursor);

        let mut insert_text = String::new();
        if previous.is_some_and(|ch| *ch != ' ') {
            insert_text.push(' ');
        }

        insert_text.push_str(reference);

        if !reference.ends_with('.') && next.is_some_and(|ch| *ch != ' ') {
            insert_text.push(' ');
        }

        insert_text
    }

    fn reference_insert_cursor(line: &str, cursor: usize) -> usize {
        let chars = line.chars().collect::<Vec<_>>();
        let cursor = cursor.min(chars.len());
        let Some(current) = chars.get(cursor).copied() else {
            return cursor;
        };

        if current == ' ' {
            return cursor;
        }

        let previous = cursor.checked_sub(1).and_then(|index| chars.get(index));
        if matches!(current, ')' | ']' | '}') && previous.is_some_and(|ch| *ch == ' ') {
            return cursor;
        }

        if matches!(current, ')' | ']' | '}') {
            return cursor + 1;
        }

        let mut insert_cursor = cursor + 1;
        while insert_cursor < chars.len() {
            let ch = chars[insert_cursor];
            if ch == ' ' || matches!(ch, ')' | ']' | '}') {
                break;
            }
            insert_cursor += 1;
        }

        insert_cursor
    }

    pub fn insert_script_reference(&mut self, reference: &str) {
        if !self.script_editor_fullscreen {
            self.enter_script_editor();
        }

        let line_idx = self.script_editor.current_field();
        let line = self.script_editor.current_text().to_string();
        let cursor = self
            .script_editor
            .cursor_position()
            .min(line.chars().count());
        let insert_cursor = Self::reference_insert_cursor(&line, cursor);
        let byte_idx = Self::char_to_byte_idx(&line, insert_cursor);
        let insert_text = Self::reference_insert_text(&line, insert_cursor, reference);
        let mut updated_line = line;
        updated_line.insert_str(byte_idx, &insert_text);

        self.script_editor
            .data_provider_mut()
            .set_field_value(line_idx, updated_line);
        let inserted_cursor = if reference.ends_with(" via )") {
            insert_cursor + insert_text.chars().count() - 1
        } else {
            insert_cursor + insert_text.chars().count()
        };
        self.script_editor.set_cursor_position(inserted_cursor);
        self.script_editor.dismiss_suggestions();
        self.mark_script_changed();
        if reference.ends_with('.') {
            self.script_editor.check_suggestion_trigger();
        }
    }

    pub fn build_dependency_picker(&self) -> PickerData {
        let mut current_column_entries = Vec::new();
        let mut table_entries = Vec::new();
        let mut linked_column_entries = Vec::new();
        let current_table = self.state.selected_table_name.as_deref();

        if let Some(table_name) = current_table {
            if let Some(columns) = self.state.table_columns_by_table.get(table_name) {
                for column in columns {
                    if !self.can_reference_current_column(column) {
                        continue;
                    }

                    current_column_entries.push(Self::build_reference_picker_entry(
                        "current column",
                        table_name,
                        Some(column),
                        self.state.column_type_for(table_name, column),
                        &format!("@{}", column),
                        "same table",
                    ));
                }
            }
        }

        for table_name in &self.state.available_table_names {
            table_entries.push(Self::build_table_picker_entry(table_name));

            for (operation, label) in [
                ("count_rows", "related row count"),
                ("exists", "related row existence"),
            ] {
                linked_column_entries.push(Self::build_reference_picker_entry(
                    label,
                    table_name,
                    None,
                    None,
                    &format!("@{}({} via )", operation, table_name),
                    "aggregate",
                ));
            }

            linked_column_entries.push(Self::build_reference_picker_entry(
                "linked table prefix",
                table_name,
                None,
                None,
                &format!("@{}.", table_name),
                "dependency",
            ));

            if let Some(columns) = self.state.table_columns_by_table.get(table_name) {
                for column in columns {
                    linked_column_entries.push(Self::build_reference_picker_entry(
                        "linked column",
                        table_name,
                        Some(column),
                        self.state.column_type_for(table_name, column),
                        &format!("@{}.{}", table_name, column),
                        "dependency",
                    ));

                    let column_type = self.state.column_type_for(table_name, column);
                    let normalized_type = column_type.unwrap_or_default().to_ascii_lowercase();
                    let mut operations = vec!["count", "count_distinct"];
                    if normalized_type == "int"
                        || normalized_type == "money"
                        || normalized_type == "numeric"
                    {
                        operations.splice(0..0, ["sum", "min", "max"]);
                    } else if normalized_type == "boolean" {
                        operations.splice(0..0, ["any", "all"]);
                    }
                    for operation in operations {
                        linked_column_entries.push(Self::build_reference_picker_entry(
                            "related aggregate",
                            table_name,
                            Some(column),
                            column_type,
                            &format!("@{}({}.{} via )", operation, table_name, column),
                            "aggregate",
                        ));
                    }
                }
            }
        }

        let mut picker = PickerData::with_entries(current_column_entries.clone())
            .with_field_weights(client_field_weights());
        picker.title = Some(crate::tr!("picker-logic-refs-title"));
        picker.query_placeholder = crate::tr!("picker-logic-refs-placeholder");
        picker.empty_preview = crate::tr!("picker-no-logic-refs-match");
        picker.set_scopes(vec![
            PickerScope::new(
                "table",
                crate::tr!("object-type-table"),
                vec!["table".to_string()],
            )
            .with_completion_key("table")
            .with_value_token_limit(1),
            PickerScope::new(
                "column",
                crate::tr!("object-type-column"),
                vec!["column".to_string()],
            )
            .with_aliases(["col"])
            .with_completion_key("column")
            .with_value_token_limit(1),
            PickerScope::new(
                "kind",
                crate::tr!("object-type-kind"),
                vec!["reference_kind".to_string()],
            )
            .with_completion_key("reference_kind")
            .with_value_token_limit(1),
        ]);
        let add_logic_mode =
            AddLogicPickerState::new(current_column_entries, table_entries, linked_column_entries);
        picker.set_add_logic_mode(add_logic_mode);
        picker
    }

    fn can_reference_current_column(&self, column: &str) -> bool {
        !matches!(column, "id" | "deleted" | "created_at" | "row_revision")
            && column != self.state.target_column.trim()
    }

    fn build_table_picker_entry(table_name: &str) -> PickerEntry {
        PickerEntry::new(
            table_name,
            vec![
                format!("table     {}", table_name),
                "select to complete %table".to_string(),
            ],
        )
        .with_fields(vec![
            PickerField::new("kind", ADD_LOGIC_PICKER_TABLE_KIND),
            PickerField::new("table", table_name),
            PickerField::new("column", ""),
        ])
    }

    pub fn rebuild_selected_table_picker_entries(
        picker: &mut PickerData,
        table_name: &str,
        columns: &[String],
        column_types: &std::collections::HashMap<String, String>,
    ) {
        let has_kind_scope =
            parse_add_logic_picker_command_query(&picker.input.text()).has_command(&["kind"]);
        let entries = {
            let Some(mode) = picker.add_logic_mode_mut() else {
                return;
            };

            mode.linked_column_entries
                .retain(|entry| !Self::entry_table_matches(entry, table_name));

            mode.linked_column_entries
                .push(Self::build_reference_picker_entry(
                    "linked table prefix",
                    table_name,
                    None,
                    None,
                    &format!("@{}.", table_name),
                    "dependency",
                ));

            for column in columns {
                let column_type = column_types.get(column).map(String::as_str);
                mode.linked_column_entries
                    .push(Self::build_reference_picker_entry(
                        "linked column",
                        table_name,
                        Some(column),
                        column_type,
                        &format!("@{}.{}", table_name, column),
                        "dependency",
                    ));
            }

            mode.selected_table = Some(table_name.to_string());
            mode.linked_column_entries
                .iter()
                .filter(|entry| Self::entry_table_matches(entry, table_name))
                .filter(|entry| {
                    has_kind_scope
                        || entry.fields.iter().any(|field| {
                            field.key == "reference_kind" && field.value == "linked column"
                        })
                })
                .cloned()
                .collect()
        };

        picker.set_entries(entries);
    }

    fn entry_table_matches(entry: &PickerEntry, table_name: &str) -> bool {
        entry
            .fields
            .iter()
            .any(|field| field.key == "table" && field.value == table_name)
    }

    fn build_reference_picker_entry(
        kind: &str,
        table_name: &str,
        column: Option<&str>,
        column_type: Option<&str>,
        reference: &str,
        scope: &str,
    ) -> PickerEntry {
        let column_label = column.unwrap_or("");
        let label = if column_label.is_empty() {
            table_name.to_string()
        } else {
            column_label.to_string()
        };
        let type_label = column_type
            .filter(|value| !value.trim().is_empty())
            .unwrap_or("unknown");
        let preview_lines = vec![
            format!("type      {}", type_label),
            format!("table     {}", table_name),
            format!(
                "column    {}",
                if column_label.is_empty() {
                    "pending"
                } else {
                    column_label
                }
            ),
            format!("reference {}", reference),
            format!("kind      {}", kind),
        ];

        PickerEntry::new(label, preview_lines).with_fields(vec![
            PickerField::new("kind", ADD_LOGIC_PICKER_KIND),
            PickerField::new("reference", reference),
            PickerField::new("table", table_name),
            PickerField::new("column", column_label),
            PickerField::new("type", type_label),
            PickerField::new("reference_kind", kind),
            PickerField::new("scope", scope),
        ])
    }

    pub fn refresh_dependency_picker_entries(picker: &mut PickerData) {
        let query = picker.input.text();
        let parsed = parse_add_logic_picker_command_query(&query);
        let has_table_scope = parsed.has_command(&["table"]);
        let has_kind_scope = parsed.has_command(&["kind"]);

        let entries = {
            let Some(mode) = picker.add_logic_mode_mut() else {
                return;
            };
            let scoped_table = Self::table_scope_value(&query, &mode.table_entries);

            if !has_table_scope {
                mode.selected_table = None;
                mode.selected_column = None;
                mode.current_column_entries.clone()
            } else if let Some(selected_table) =
                scoped_table.or_else(|| mode.selected_table.clone())
            {
                mode.selected_table = Some(selected_table.clone());
                let column_entries = mode
                    .linked_column_entries
                    .iter()
                    .filter(|entry| {
                        entry
                            .fields
                            .iter()
                            .any(|field| field.key == "table" && field.value == selected_table)
                    })
                    .filter(|entry| {
                        has_kind_scope
                            || entry.fields.iter().any(|field| {
                                field.key == "reference_kind" && field.value == "linked column"
                            })
                    })
                    .cloned()
                    .collect::<Vec<_>>();

                if let Some((_, column_name)) =
                    Self::reference_column_context_value(&query, &column_entries)
                {
                    mode.selected_column = Some(column_name.clone());
                    Vec::new()
                } else {
                    mode.selected_column = None;
                    column_entries
                }
            } else {
                mode.selected_column = None;
                mode.table_entries.clone()
            }
        };

        picker.set_entries(entries);
    }

    pub fn selected_dependency_reference(picker: &PickerData) -> Option<String> {
        let entry = picker.selected_entry()?;
        let kind = entry
            .fields
            .iter()
            .find(|field| field.key == "kind")
            .map(|field| field.value.as_str())?;
        if kind != ADD_LOGIC_PICKER_KIND {
            return None;
        }

        let reference = entry
            .fields
            .iter()
            .find(|field| field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD)
            .map(|field| field.value.clone())?;

        Some(reference)
    }

    fn reference_column_context_value(
        query: &str,
        entries: &[PickerEntry],
    ) -> Option<(String, String)> {
        let column_name = Self::completed_reference_column_query_value(query)?;
        entries
            .iter()
            .find(|entry| {
                entry.fields.iter().any(|field| {
                    field.key == "column" && field.value == column_name && !field.value.is_empty()
                })
            })
            .and_then(|entry| {
                let table_name = entry
                    .fields
                    .iter()
                    .find(|field| field.key == "table")
                    .map(|field| field.value.clone())?;
                Some((table_name, column_name))
            })
    }

    fn completed_reference_column_query_value(query: &str) -> Option<String> {
        let parsed = parse_add_logic_picker_command_query(query);
        let tokens = parsed.tokens();
        let candidate_index = if parsed.ends_with_whitespace() {
            tokens.len().checked_sub(1)?
        } else if tokens
            .last()
            .is_some_and(|token| token.chars().all(|ch| ch.is_ascii_digit()))
        {
            tokens.len().checked_sub(2)?
        } else {
            return None;
        };
        let candidate = tokens[candidate_index].as_str();
        if candidate.starts_with('%') || candidate.chars().all(|ch| ch.is_ascii_digit()) {
            return None;
        }

        let previous = candidate_index
            .checked_sub(1)
            .and_then(|index| tokens.get(index));
        match previous.map(String::as_str) {
            Some("%column") => {}
            Some("%table") | Some("%kind") => return None,
            _ => {
                let last_scope = tokens[..candidate_index]
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, token)| token.starts_with('%'));
                if let Some((scope_index, scope)) = last_scope {
                    match scope.as_str() {
                        "%kind" | "%column" => return None,
                        "%table" if scope_index + 1 >= candidate_index => return None,
                        _ => {}
                    }
                }
            }
        }

        Some(candidate.to_string())
    }

    fn table_scope_value(query: &str, table_entries: &[PickerEntry]) -> Option<String> {
        let parsed = parse_add_logic_picker_command_query(query);
        let tokens = parsed.tokens();
        for (index, token) in tokens.iter().enumerate() {
            if token != "%table" {
                continue;
            }

            let table_name = tokens.get(index + 1)?;
            let table_value_is_complete =
                tokens.get(index + 2).is_some() || parsed.ends_with_whitespace();
            if !table_value_is_complete {
                return None;
            }

            return table_entries
                .iter()
                .find(|entry| {
                    entry
                        .fields
                        .iter()
                        .any(|field| field.key == "table" && field.value == *table_name)
                })
                .map(|entry| entry.label.clone());
        }

        None
    }

    pub fn input_mode(&self, focus: Option<&FocusTarget>) -> AppMode {
        match focus {
            Some(FocusTarget::InternalCanvasField(field))
                if *field == SCRIPT_PREVIEW_FIELD_INDEX && self.script_editor_fullscreen =>
            {
                self.script_editor.mode()
            }
            Some(FocusTarget::CanvasField(_)) => self.editor.mode(),
            _ => AppMode::Nor,
        }
    }

    pub fn is_script_preview_focus(&self, focus: Option<&FocusTarget>) -> bool {
        self.is_script_preview_section_focus(focus) || self.is_script_editor_focus(focus)
    }

    pub fn is_script_preview_section_focus(&self, focus: Option<&FocusTarget>) -> bool {
        matches!(
            focus,
            Some(FocusTarget::Section(section))
                if *section == AddLogicSection::ScriptPreview as usize
        )
    }

    pub fn is_script_editor_focus(&self, focus: Option<&FocusTarget>) -> bool {
        matches!(
            focus,
            Some(FocusTarget::InternalCanvasField(field))
                if *field == SCRIPT_PREVIEW_FIELD_INDEX
        )
    }

    pub fn preview_focus_target(&self) -> FocusTarget {
        FocusTarget::Section(AddLogicSection::ScriptPreview as usize)
    }

    pub fn script_editor_focus_target(&self) -> FocusTarget {
        FocusTarget::InternalCanvasField(SCRIPT_PREVIEW_FIELD_INDEX)
    }

    pub fn previous_canvas_focus_before_preview(&self) -> FocusTarget {
        FocusTarget::CanvasField(SCRIPT_PREVIEW_FIELD_INDEX.saturating_sub(1))
    }

    pub fn handle_editor_boundary(&self, boundary: BoundaryExit) -> FocusIntent {
        match boundary {
            BoundaryExit::Top => FocusIntent::ExitCanvasBackward,
            BoundaryExit::Bottom => crate::focus_manager::focus_set(self.preview_focus_target()),
        }
    }

    pub fn profile_name(&self) -> &str {
        &self.state.profile_name
    }

    pub fn selected_table_name(&self) -> Option<&String> {
        self.state.selected_table_name.as_ref()
    }

    pub fn is_script_editor_active(&self) -> bool {
        self.script_editor_fullscreen
    }

    pub fn enter_script_editor(&mut self) {
        let _ = self.script_editor.exit_edit_mode();
        self.script_editor.dismiss_suggestions();
        self.script_editor_fullscreen = true;
    }

    pub fn enter_script_insert_mode(&mut self) {
        self.script_editor.enter_edit_mode();
    }

    pub fn enter_script_append_mode(&mut self) {
        self.script_editor.enter_append_mode();
    }

    pub fn exit_script_editor(&mut self) {
        let _ = self.script_editor.exit_edit_mode();
        self.script_editor.dismiss_suggestions();
        self.sync_script_content();
        self.script_editor_fullscreen = false;
    }

    pub fn handle_key_event(
        &mut self,
        key_event: crossterm::event::KeyEvent,
    ) -> tui_pages::canvas::KeyEventOutcome {
        self.editor.handle_key_event(key_event)
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
    }

    fn validate_for_save(&mut self) -> anyhow::Result<Option<AppAction>> {
        self.sync_from_editor();

        if self.state.selected_table_id.is_none() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: crate::tr!("error-cannot-save-no-target-table"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.state.logic_name_input.trim().is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: crate::tr!("error-cannot-save-logic-name-empty"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        if self.state.target_column.trim().is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: crate::tr!("error-cannot-save-target-column"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        self.sync_script_content();
        let script_content = self.state.script_content.clone();
        if script_content.trim().is_empty() {
            return Ok(Some(AppAction::ShowDialog {
                title: crate::tr!("dialog-save-error-title"),
                message: crate::tr!("error-cannot-save-script-empty"),
                buttons: vec![crate::tr!("common-ok")],
                purpose: DialogPurpose::LoginFailed,
            }));
        }

        Ok(Some(AppAction::TriggerSaveLogic {
            draft: self.state.clone(),
        }))
    }
}

impl fmt::Debug for AddLogicPageState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddLogicPageState")
            .field("state", &self.state)
            .field("editor", &self.editor)
            .field("script_editor_fullscreen", &self.script_editor_fullscreen)
            .field("script_editor_mode", &self.script_editor.mode())
            .finish()
    }
}

impl ActionHandler for AddLogicPageState {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.validate_for_save().map(Into::into)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(PageActionResult::app(AppAction::CloseCurrentBuffer))
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                    return Ok(PageActionResult::none());
                }

                if self.is_script_editor_focus(Some(focus))
                    && self.script_editor.is_suggestions_open()
                {
                    let _ = self.script_editor.apply_suggestion();
                    self.script_editor.check_suggestion_trigger();
                    return Ok(PageActionResult::none());
                }

                if self.is_script_preview_section_focus(Some(focus)) {
                    self.enter_script_editor();
                    return Ok(PageActionResult::focus(crate::focus_manager::focus_set(
                        self.script_editor_focus_target(),
                    )));
                }

                Ok(PageActionResult::none())
            }
            _ => Ok(PageActionResult::unhandled()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = AddLogicButton::from_index(index) else {
            return Ok(PageActionResult::unhandled());
        };

        match button {
            AddLogicButton::Save => self.validate_for_save().map(Into::into),
            AddLogicButton::Cancel => Ok(PageActionResult::app(AppAction::CloseCurrentBuffer)),
        }
    }
}

impl Focusable for AddLogicPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(AddLogicState::INPUT_FIELD_COUNT)
            .internal_canvas_field(SCRIPT_PREVIEW_FIELD_INDEX)
            .section(AddLogicSection::ScriptPreview as usize)
            .button(AddLogicButton::Save.index())
            .button(AddLogicButton::Cancel.index())
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn make_page() -> AddLogicPageState {
        let mut page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
            "total".to_string(),
        );
        page.state.set_table_columns_with_types(
            "invoice",
            vec![
                ("amount".to_string(), "numeric".to_string()),
                ("tax".to_string(), "numeric".to_string()),
            ],
        );
        page.state
            .set_linked_table_names(vec!["department".to_string()]);
        page.state
            .set_available_table_names(vec!["department".to_string(), "project".to_string()]);
        page.state
            .set_table_relationships(std::collections::HashMap::from([
                ("invoice".to_string(), vec!["department".to_string()]),
                ("department".to_string(), Vec::new()),
                ("project".to_string(), vec!["department".to_string()]),
            ]));
        page.sync_script_editor_context_from_state();
        page.enter_script_editor();
        page.enter_script_insert_mode();
        page
    }

    #[test]
    fn preview_focus_is_readonly_until_editor_is_entered() {
        let page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
            "total".to_string(),
        );

        assert_eq!(
            page.input_mode(Some(&page.preview_focus_target())),
            AppMode::Nor
        );
    }

    #[test]
    fn focus_targets_keep_script_preview_as_pane_and_editor_internal() {
        let page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
            "total".to_string(),
        );

        assert_eq!(
            page.focus_targets(),
            vec![
                FocusTarget::CanvasField(0),
                FocusTarget::CanvasField(1),
                FocusTarget::InternalCanvasField(SCRIPT_PREVIEW_FIELD_INDEX),
                FocusTarget::Section(AddLogicSection::ScriptPreview as usize),
                FocusTarget::Button(AddLogicButton::Save.index()),
                FocusTarget::Button(AddLogicButton::Cancel.index()),
            ]
        );
    }

    #[test]
    fn script_editor_enters_normal_mode_first_and_tracks_exit_state() {
        let mut page = AddLogicPageState::new(
            "finance".to_string(),
            1,
            "invoice".to_string(),
            "total".to_string(),
        );

        page.enter_script_editor();
        assert!(page.script_editor_fullscreen);
        assert_eq!(
            page.input_mode(Some(&page.script_editor_focus_target())),
            AppMode::Nor
        );

        page.enter_script_insert_mode();
        assert_eq!(
            page.input_mode(Some(&page.script_editor_focus_target())),
            AppMode::Ins
        );

        let _ = page.script_editor.exit_edit_mode();
        assert_eq!(
            page.input_mode(Some(&page.script_editor_focus_target())),
            AppMode::Nor
        );

        page.exit_script_editor();
        assert!(!page.script_editor_fullscreen);
        assert_eq!(
            page.input_mode(Some(&page.preview_focus_target())),
            AppMode::Nor
        );
    }

    #[test]
    fn blank_script_does_not_offer_suggestions() {
        let mut page = make_page();

        page.script_editor.check_suggestion_trigger();

        assert!(!page.script_editor.is_suggestions_open());
        assert!(page.script_editor.suggestions().is_empty());
    }

    #[test]
    fn at_symbol_triggers_reference_suggestions() {
        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);

        page.script_editor.check_suggestion_trigger();

        assert!(page.script_editor.is_suggestions_open());
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@add(")
        );
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@sub(")
        );
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@amount")
        );
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@department.")
        );
    }

    #[test]
    fn table_prefix_suggests_linked_columns() {
        let mut page = make_page();
        page.state.set_table_columns_with_types(
            "department",
            vec![("bonus".to_string(), "integer".to_string())],
        );
        page.sync_script_editor_context_from_state();

        let script = "@department.bo";
        page.script_editor.set_text(script);
        page.script_editor
            .set_cursor_position(script.chars().count());

        page.script_editor.check_suggestion_trigger();

        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "@department.bonus")
        );
        assert!(
            !page
                .script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store.contains("[0]"))
        );
    }

    #[test]
    fn aggregate_suggestions_advance_through_table_column_and_ranked_anchor() {
        let mut page = make_page();
        page.state.set_table_columns_with_types(
            "project",
            vec![
                ("budget".to_string(), "numeric".to_string()),
                ("price".to_string(), "money".to_string()),
                ("approved".to_string(), "boolean".to_string()),
            ],
        );
        page.sync_script_editor_context_from_state();
        page.script_editor.set_text("@sum(".to_string());
        page.script_editor.set_cursor_position(5);
        page.script_editor.check_suggestion_trigger();

        let project = page
            .script_editor
            .suggestions()
            .iter()
            .position(|suggestion| suggestion.value_to_store == "project.")
            .expect("project table should be suggested");
        for _ in 0..project {
            page.script_editor.suggestions_next();
        }
        let _ = page.script_editor.apply_suggestion();
        page.script_editor.check_suggestion_trigger();

        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "budget via ")
        );
        assert!(
            page.script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "price via ")
        );
        assert!(
            !page
                .script_editor
                .suggestions()
                .iter()
                .any(|suggestion| suggestion.value_to_store == "approved via ")
        );
        let _ = page.script_editor.apply_suggestion();
        page.script_editor.check_suggestion_trigger();

        assert_eq!(
            page.script_editor.suggestions()[0].value_to_store,
            "department)"
        );
        let _ = page.script_editor.apply_suggestion();
        assert_eq!(
            page.script_editor.current_text(),
            "@sum(project.budget via department)"
        );
    }

    #[test]
    fn dependency_picker_offers_money_aggregates() {
        let mut page = make_page();
        page.state.set_table_columns_with_types(
            "project",
            vec![("price".to_string(), "money".to_string())],
        );

        let mut picker = page.build_dependency_picker();
        picker
            .input
            .set_text("%table project %kind aggregate".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert!(picker.rows.entries().iter().any(|entry| {
            entry.fields.iter().any(|field| {
                field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD
                    && field.value == "@sum(project.price via )"
            })
        }));
    }

    #[test]
    fn linked_table_template_places_cursor_after_dot() {
        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);
        page.script_editor.check_suggestion_trigger();

        let template_index = page
            .script_editor
            .suggestions()
            .iter()
            .position(|suggestion| suggestion.value_to_store == "@department.")
            .expect("linked table template should exist");
        for _ in 0..template_index {
            page.script_editor.suggestions_next();
        }

        let _ = page.script_editor.apply_suggestion();
        assert_eq!(page.script_editor.current_text(), "@department.");
        assert_eq!(
            page.script_editor.cursor_position(),
            "@department.".chars().count()
        );
    }

    #[test]
    fn dependency_picker_starts_with_current_columns_except_target() {
        let mut page = make_page();
        page.state.set_table_columns_with_types(
            "invoice",
            vec![
                ("amount".to_string(), "numeric".to_string()),
                ("total".to_string(), "numeric".to_string()),
            ],
        );

        let picker = page.build_dependency_picker();
        let references = picker
            .rows.entries()
            .iter()
            .filter_map(|entry| {
                entry
                    .fields
                    .iter()
                    .find(|field| field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD)
                    .map(|field| field.value.as_str())
            })
            .collect::<Vec<_>>();

        assert!(references.contains(&"@amount"));
        assert!(!references.contains(&"@total"));
        assert!(!references.contains(&"@department."));

        let amount_entry = picker
            .rows.entries()
            .iter()
            .find(|entry| {
                entry.fields.iter().any(|field| {
                    field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD && field.value == "@amount"
                })
            })
            .expect("amount reference entry");
        assert_eq!(amount_entry.label, "amount");
        assert!(
            amount_entry
                .preview_lines
                .iter()
                .any(|line| line == "type      numeric")
        );
    }

    #[test]
    fn dependency_picker_column_scope_tab_completes_selected_column() {
        let page = make_page();
        let mut picker = page.build_dependency_picker();
        picker.input.set_text("%column ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        picker.refresh_filter();

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("amount")
        );
        assert_eq!(picker.input.suggestion_suffix(), Some("amount"));

        let outcome = picker.autocomplete_selected();

        assert_eq!(outcome, tui_pages::canvas::TextInputEventOutcome::Handled);
        assert_eq!(picker.input.text(), "%column amount");

        picker.input.set_text("%column amount ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert_eq!(
            AddLogicPageState::selected_dependency_reference(&picker).as_deref(),
            Some("@amount")
        );
    }

    #[test]
    fn dependency_picker_table_scope_switches_to_tables_then_columns() {
        let mut page = make_page();
        page.state.set_table_columns_with_types(
            "department",
            vec![("bonus".to_string(), "integer".to_string())],
        );

        let mut picker = page.build_dependency_picker();
        picker.input.set_text("%table ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);

        assert!(
            picker
                .rows.entries()
                .iter()
                .any(|entry| entry.label == "department")
        );
        assert!(
            picker
                .rows.entries()
                .iter()
                .any(|entry| entry.label == "project")
        );

        picker.input.set_text("%table department".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert!(
            picker
                .rows.entries()
                .iter()
                .any(|entry| entry.label == "department")
        );
        assert!(!picker.rows.entries().iter().any(|entry| {
            entry.fields.iter().any(|field| {
                field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD && field.value == "@department.bonus"
            })
        }));

        picker.input.set_text("%table department ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert_eq!(picker.input.suggestion_suffix(), Some("bonus"));

        let references = picker
            .rows.entries()
            .iter()
            .filter_map(|entry| {
                entry
                    .fields
                    .iter()
                    .find(|field| field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD)
                    .map(|field| field.value.as_str())
            })
            .collect::<Vec<_>>();

        assert!(references.contains(&"@department.bonus"));
        assert!(!references.contains(&"@department."));
        assert!(!references.contains(&"@department.bonus[0]"));

        let bonus_entry = picker
            .rows.entries()
            .iter()
            .find(|entry| {
                entry.fields.iter().any(|field| {
                    field.key == ADD_LOGIC_PICKER_REFERENCE_FIELD
                        && field.value == "@department.bonus"
                })
            })
            .expect("department bonus reference entry");
        assert_eq!(bonus_entry.label, "bonus");
        assert!(
            bonus_entry
                .preview_lines
                .iter()
                .any(|line| line == "type      integer")
        );

        picker
            .input
            .set_text("%table department bonus ".to_string());
        AddLogicPageState::refresh_dependency_picker_entries(&mut picker);
        assert!(picker.rows.entries().is_empty());
        assert_eq!(picker.input.suggestion_suffix(), None);
        assert_eq!(
            AddLogicPageState::selected_dependency_reference(&picker),
            None
        );
    }

    #[test]
    fn insert_script_reference_writes_at_cursor_and_marks_changed() {
        let mut page = make_page();
        page.script_editor.set_text("(+  )");
        page.script_editor.set_cursor_position(3);
        page.state.has_unsaved_changes = false;

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+ @amount )");
        assert_eq!(page.script_editor.cursor_position(), 10);
        assert!(page.state.has_unsaved_changes);
        assert_eq!(page.state.script_content, "(+ @amount )");
    }

    #[test]
    fn insert_script_reference_adds_leading_space_after_non_space() {
        let mut page = make_page();
        page.script_editor.set_text("(+".to_string());
        page.script_editor.set_cursor_position(2);

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+ @amount");
        assert_eq!(page.script_editor.cursor_position(), 10);
    }

    #[test]
    fn insert_script_reference_appends_after_current_last_character() {
        let mut page = make_page();
        page.script_editor.set_text("(+".to_string());
        page.script_editor.set_cursor_position(1);

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+ @amount");
        assert_eq!(page.script_editor.cursor_position(), 10);
    }

    #[test]
    fn insert_script_reference_adds_trailing_space_before_non_space() {
        let mut page = make_page();
        page.script_editor.set_text("(+ )");
        page.script_editor.set_cursor_position(3);

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+ @amount )");
        assert_eq!(page.script_editor.cursor_position(), 11);
    }

    #[test]
    fn insert_script_reference_adds_both_spaces_between_non_spaces() {
        let mut page = make_page();
        page.script_editor.set_text("(+tax)");
        page.script_editor.set_cursor_position(2);

        page.insert_script_reference("@amount");

        assert_eq!(page.script_editor.current_text(), "(+tax @amount )");
        assert_eq!(page.script_editor.cursor_position(), 14);
    }

    #[test]
    fn inserting_linked_table_prefix_requests_column_autocomplete() {
        let mut page = make_page();

        page.insert_script_reference("@new_department.");

        assert_eq!(
            page.script_editor
                .data_provider()
                .awaiting_column_autocomplete(),
            Some("new_department".to_string())
        );
    }

    #[test]
    fn select_accepts_script_suggestion_on_internal_editor_focus() {
        let (login_tx, _) = tokio::sync::mpsc::channel(1);
        let (register_tx, _) = tokio::sync::mpsc::channel(1);
        let (change_password_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_table_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_logic_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_validation_tx, _) = tokio::sync::mpsc::channel(1);
        let (save_form_tx, _) = tokio::sync::mpsc::channel(1);
        let (import_tx, _) = tokio::sync::mpsc::channel(1);
        let app_state = crate::state::app::state::AppState::new(
            login_tx,
            register_tx,
            change_password_tx,
            save_table_tx,
            save_logic_tx,
            save_validation_tx,
            save_form_tx,
            import_tx,
        )
        .expect("test app state should build");

        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);
        page.script_editor.check_suggestion_trigger();

        let first_suggestion = page
            .script_editor
            .suggestions()
            .first()
            .expect("root reference should have suggestions")
            .value_to_store
            .clone();
        let result = page
            .handle_action(
                &app_state,
                &page.script_editor_focus_target(),
                &ResolvedAction::Intent(tui_pages::InteractionIntent::Select),
            )
            .expect("select should succeed");

        assert!(result.focus_intent.is_none());
        assert_eq!(page.script_editor.current_text(), first_suggestion);
    }

    #[test]
    fn applying_script_suggestion_closes_dropdown_until_next_trigger() {
        let mut page = make_page();
        page.script_editor.set_text("@");
        page.script_editor.set_cursor_position(1);
        page.script_editor.check_suggestion_trigger();

        assert!(page.script_editor.is_suggestions_open());
        let _ = page.script_editor.apply_suggestion();
        assert!(!page.script_editor.is_suggestions_open());
        assert!(page.script_editor.suggestions().is_empty());
    }
}
