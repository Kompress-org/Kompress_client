use crate::buffer::{DocumentArchiveEntry, PrintContext, PrintPreviewData};
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::pages::forms::FormState;
use crate::state::app::state::AppState;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use ratatui::widgets::ListState;
use tui_pages::canvas::{DataProvider, FormEditor};
use tui_pages::define_buttons;

const DEFAULT_TEMPLATE_DIR: &str = "/home/priec/Documents/programming/test/typst/generic";

define_buttons!(PrintButton { Export, Cancel });
define_buttons!(PrintPreviewButton { Edit, Save, Close });
pub const DOCUMENT_ARCHIVE_CATEGORIES_SECTION: usize = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintSection {
    Templates,
    Targets,
    Sources,
}

#[derive(Debug, Clone)]
pub struct PrintTemplate {
    pub name: String,
    pub template_path: PathBuf,
    pub kind: PrintTemplateKind,
    pub sample_json_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintTemplateKind {
    Typst,
    Text,
}

impl PrintTemplateKind {
    pub fn label(self) -> &'static str {
        match self {
            PrintTemplateKind::Typst => "Typst",
            PrintTemplateKind::Text => "Text",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PrintTarget {
    pub path: String,
    pub value_type: String,
    pub depth: usize,
    pub mappable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintSource {
    CurrentField { field: String },
    RelatedField { row: String, field: String },
    SelectedArrayField { array_path: String, field: String },
    Constant { value: String },
    Empty,
}

impl PrintSource {
    pub fn label(&self) -> String {
        match self {
            PrintSource::CurrentField { field } => format!("current.{field}"),
            PrintSource::RelatedField { row, field } => format!("{row}.{field}"),
            PrintSource::SelectedArrayField { array_path, field } => {
                format!("{array_path}.{field}")
            }
            PrintSource::Constant { value } => format!("constant {value:?}"),
            PrintSource::Empty => "empty".to_string(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PrintSourceOption {
    pub label: String,
    pub source: PrintSource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintSelectedRow {
    pub profile_name: String,
    pub table_name: String,
    pub record_id: i64,
    pub values: HashMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct PrintState {
    pub context: Option<PrintContext>,
    pub templates: Vec<PrintTemplate>,
    pub selected_template_index: Option<usize>,
    pub target_entries: Vec<PrintTarget>,
    pub selected_target_index: Option<usize>,
    pub source_options: Vec<PrintSourceOption>,
    pub mappings: HashMap<String, PrintSource>,
    pub selected_array_rows: HashMap<String, Vec<PrintSelectedRow>>,
    pub template_list_state: ListState,
    pub target_list_state: ListState,
    pub source_list_state: ListState,
    pub status: Option<String>,
}

#[derive(Debug)]
pub struct PrintPreviewState {
    pub data: PrintPreviewData,
    pub editing: bool,
    pub editor: FormEditor<PrintPreviewFormState>,
    pub output_spans: Vec<PrintPreviewOutputSpan>,
    pub archive_categories: Vec<DocumentArchiveCategory>,
    pub selected_archive_category_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentArchiveCategory {
    pub label: String,
    pub template_name: Option<String>,
    pub template_kind: Option<String>,
    pub template_path: Option<String>,
    pub entry_indices: Vec<usize>,
}

impl PrintPreviewState {
    pub fn new(data: PrintPreviewData) -> Self {
        let editor = FormEditor::new(PrintPreviewFormState::from_json_text(&data.data_json));
        let output_spans = preview_output_spans(&data);
        let archive_categories = document_archive_categories(&data.archive_entries);
        Self {
            data,
            editing: false,
            editor,
            output_spans,
            archive_categories,
            selected_archive_category_index: None,
        }
    }

    pub fn is_archive_index(&self) -> bool {
        self.data.is_documents_index()
    }

    pub fn selected_archive_category(&self) -> Option<&DocumentArchiveCategory> {
        self.selected_archive_category_index
            .and_then(|index| self.archive_categories.get(index))
    }

    fn open_latest_archive_entry(&mut self, category_index: usize) {
        self.selected_archive_category_index = Some(category_index);
        let Some(category) = self.selected_archive_category() else {
            return;
        };
        let Some(data_index) = category.entry_indices.first().copied() else {
            return;
        };
        let Some(entry) = self.data.archive_entries.get(data_index).cloned() else {
            return;
        };

        self.data.context = None;
        self.data.document_run_id = entry.document_run_id;
        self.data.source_records = entry.source_records;
        self.data.template_name = entry.template_name;
        self.data.template_kind = entry.template_kind;
        self.data.template_path = entry.template_path;
        self.data.data_json = entry.data_json.clone();
        self.data.rendered_output = entry.data_json;
        self.data.output_path = None;
        self.editing = false;
        self.editor = FormEditor::new(PrintPreviewFormState::from_json_text(&self.data.data_json));
        self.refresh_output_spans();
    }

    pub fn edited_json(&self) -> Value {
        self.editor.data_provider().to_json()
    }

    pub fn field_value(&self, index: usize) -> Option<&str> {
        let provider = self.editor.data_provider();
        if index < provider.field_count() {
            Some(provider.field_value(index))
        } else {
            None
        }
    }

    pub fn field_path(&self, index: usize) -> Option<&str> {
        self.editor
            .data_provider()
            .fields
            .get(index)
            .map(|field| field.label.as_str())
    }

    pub fn refresh_output_spans(&mut self) {
        self.output_spans = preview_output_spans(&self.data);
    }
}

#[derive(Clone, Debug)]
pub struct PrintPreviewFormState {
    fields: Vec<PrintPreviewField>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintPreviewOutputSpan {
    pub path: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug)]
struct PrintPreviewField {
    label: String,
    path: Vec<JsonPathSegment>,
    value: String,
    value_kind: PrintPreviewValueKind,
}

#[derive(Clone, Debug)]
enum JsonPathSegment {
    Key(String),
    Index(usize),
}

#[derive(Clone, Debug)]
enum PrintPreviewValueKind {
    Null,
    Bool,
    Number,
    String,
}

impl PrintPreviewFormState {
    fn from_json_text(data_json: &str) -> Self {
        let value = serde_json::from_str::<Value>(data_json).unwrap_or(Value::Null);
        Self::from_json(&value)
    }

    fn from_json(value: &Value) -> Self {
        let mut fields = Vec::new();
        collect_preview_fields(value, &mut Vec::new(), &mut fields);
        Self { fields }
    }

    fn to_json(&self) -> Value {
        let mut root = Value::Object(Map::new());
        for field in &self.fields {
            insert_preview_value(&mut root, &field.path, field.to_json_value());
        }
        root
    }
}

impl PrintPreviewField {
    fn to_json_value(&self) -> Value {
        match self.value_kind {
            PrintPreviewValueKind::Null => {
                if self.value.trim().is_empty() || self.value.trim().eq_ignore_ascii_case("null") {
                    Value::Null
                } else {
                    Value::String(self.value.clone())
                }
            }
            PrintPreviewValueKind::Bool => match self.value.trim().to_ascii_lowercase().as_str() {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                _ => Value::String(self.value.clone()),
            },
            PrintPreviewValueKind::Number => serde_json::from_str::<serde_json::Number>(&self.value)
                .map(Value::Number)
                .unwrap_or_else(|_| Value::String(self.value.clone())),
            PrintPreviewValueKind::String => Value::String(self.value.clone()),
        }
    }
}

impl DataProvider for PrintPreviewFormState {
    fn field_count(&self) -> usize {
        self.fields.len()
    }

    fn field_name(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map(|field| field.label.as_str())
            .unwrap_or("")
    }

    fn field_value(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map(|field| field.value.as_str())
            .unwrap_or("")
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        if let Some(field) = self.fields.get_mut(index) {
            field.value = value;
        }
    }
}

fn collect_preview_fields(
    value: &Value,
    path: &mut Vec<JsonPathSegment>,
    fields: &mut Vec<PrintPreviewField>,
) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                path.push(JsonPathSegment::Key(key.clone()));
                collect_preview_fields(value, path, fields);
                path.pop();
            }
        }
        Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                path.push(JsonPathSegment::Index(index));
                collect_preview_fields(value, path, fields);
                path.pop();
            }
        }
        Value::Null => fields.push(PrintPreviewField {
            label: preview_path_label(path),
            path: path.clone(),
            value: String::new(),
            value_kind: PrintPreviewValueKind::Null,
        }),
        Value::Bool(value) => fields.push(PrintPreviewField {
            label: preview_path_label(path),
            path: path.clone(),
            value: value.to_string(),
            value_kind: PrintPreviewValueKind::Bool,
        }),
        Value::Number(value) => fields.push(PrintPreviewField {
            label: preview_path_label(path),
            path: path.clone(),
            value: value.to_string(),
            value_kind: PrintPreviewValueKind::Number,
        }),
        Value::String(value) => fields.push(PrintPreviewField {
            label: preview_path_label(path),
            path: path.clone(),
            value: value.clone(),
            value_kind: PrintPreviewValueKind::String,
        }),
    }
}

fn preview_path_label(path: &[JsonPathSegment]) -> String {
    let mut label = String::new();
    for segment in path {
        match segment {
            JsonPathSegment::Key(key) => {
                if !label.is_empty() {
                    label.push('.');
                }
                label.push_str(key);
            }
            JsonPathSegment::Index(index) => {
                label.push('[');
                label.push_str(&index.to_string());
                label.push(']');
            }
        }
    }
    if label.is_empty() {
        "value".to_string()
    } else {
        label
    }
}

fn insert_preview_value(root: &mut Value, path: &[JsonPathSegment], value: Value) {
    if path.is_empty() {
        *root = value;
        return;
    }

    let mut current = root;
    for (index, segment) in path.iter().enumerate() {
        let is_last = index + 1 == path.len();
        match segment {
            JsonPathSegment::Key(key) => {
                if !current.is_object() {
                    *current = Value::Object(Map::new());
                }
                let object = current.as_object_mut().unwrap_or_else(|| unreachable!());
                if is_last {
                    object.insert(key.clone(), value);
                    return;
                }
                let next_is_array = matches!(path.get(index + 1), Some(JsonPathSegment::Index(_)));
                current = object.entry(key.clone()).or_insert_with(|| {
                    if next_is_array {
                        Value::Array(Vec::new())
                    } else {
                        Value::Object(Map::new())
                    }
                });
            }
            JsonPathSegment::Index(array_index) => {
                if !current.is_array() {
                    *current = Value::Array(Vec::new());
                }
                let array = current.as_array_mut().unwrap_or_else(|| unreachable!());
                while array.len() <= *array_index {
                    array.push(Value::Null);
                }
                if is_last {
                    array[*array_index] = value;
                    return;
                }
                let next_is_array = matches!(path.get(index + 1), Some(JsonPathSegment::Index(_)));
                if array[*array_index].is_null() {
                    array[*array_index] = if next_is_array {
                        Value::Array(Vec::new())
                    } else {
                        Value::Object(Map::new())
                    };
                }
                current = &mut array[*array_index];
            }
        }
    }
}

#[cfg(feature = "text-template")]
fn preview_output_spans(data: &PrintPreviewData) -> Vec<PrintPreviewOutputSpan> {
    if data.template_kind.as_deref() != Some(PrintTemplateKind::Text.label()) {
        return Vec::new();
    }

    let Some(template_path) = data.template_path.as_deref() else {
        return Vec::new();
    };
    let Ok(template_text) = std::fs::read_to_string(template_path) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<Value>(&data.data_json) else {
        return Vec::new();
    };

    crate::text_template::render_with_spans(&template_text, &json)
        .1
        .into_iter()
        .map(|span| PrintPreviewOutputSpan {
            path: span.path,
            start: span.start,
            end: span.end,
        })
        .collect()
}

#[cfg(not(feature = "text-template"))]
fn preview_output_spans(_data: &PrintPreviewData) -> Vec<PrintPreviewOutputSpan> {
    Vec::new()
}

impl PrintState {
    pub fn new(context: Option<PrintContext>) -> Self {
        let templates = discover_templates(Path::new(DEFAULT_TEMPLATE_DIR));
        let mut state = Self {
            context,
            templates,
            selected_template_index: None,
            target_entries: Vec::new(),
            selected_target_index: None,
            source_options: Vec::new(),
            mappings: HashMap::new(),
            selected_array_rows: HashMap::new(),
            template_list_state: ListState::default(),
            target_list_state: ListState::default(),
            source_list_state: ListState::default(),
            status: None,
        };
        if !state.templates.is_empty() {
            state.select_template(0);
        }
        state
    }

    pub fn select_template(&mut self, index: usize) {
        if index >= self.templates.len() {
            return;
        }
        self.selected_template_index = Some(index);
        self.template_list_state.select(Some(index));
        self.mappings.clear();
        self.selected_array_rows.clear();
        self.target_entries = self
            .templates
            .get(index)
            .map(load_targets_for_template)
            .unwrap_or_default();
        if self.target_entries.is_empty() {
            self.target_list_state.select(None);
            self.selected_target_index = None;
        } else {
            self.target_list_state.select(Some(0));
            self.selected_target_index = Some(0);
        }
    }

    pub fn refresh_sources(&mut self, app_state: &AppState) {
        let mut options = Vec::new();
        if let Some(context) = self.context.as_ref() {
            if let Some(form) = app_state.form_state_for_path_ref(&context.path) {
                for (field, value) in form.fields.iter().zip(form.values.iter()) {
                    options.push(PrintSourceOption {
                        label: format!("current.{} = {}", field.data_key, value),
                        source: PrintSource::CurrentField {
                            field: field.data_key.clone(),
                        },
                    });
                }
                let mut related_rows = form.related_row_cache.iter().collect::<Vec<_>>();
                related_rows.sort_by(|left, right| left.0.cmp(right.0));
                for (row_key, row) in related_rows {
                    let mut fields = row.iter().collect::<Vec<_>>();
                    fields.sort_by(|left, right| left.0.cmp(right.0));
                    for (field, value) in fields {
                        options.push(PrintSourceOption {
                            label: format!("{row_key}.{field} = {value}"),
                            source: PrintSource::RelatedField {
                                row: row_key.clone(),
                                field: field.clone(),
                            },
                        });
                    }
                }
                let selected_array_rows = self.selected_array_rows.clone();
                for (array_path, rows) in selected_array_rows {
                    for row in rows {
                        let mut fields = row.values.iter().collect::<Vec<_>>();
                        fields.sort_by(|left, right| left.0.cmp(right.0));
                        for (field, value) in fields {
                            options.push(PrintSourceOption {
                                label: format!(
                                    "{array_path}[{}].{field} = {value}",
                                    row.record_id
                                ),
                                source: PrintSource::SelectedArrayField {
                                    array_path: array_path.clone(),
                                    field: field.clone(),
                                },
                            });
                        }
                    }
                }
                self.apply_automatic_mappings(form);
            }
        }
        options.push(PrintSourceOption {
            label: "constant \"\"".to_string(),
            source: PrintSource::Constant {
                value: String::new(),
            },
        });
        options.push(PrintSourceOption {
            label: "empty/default".to_string(),
            source: PrintSource::Empty,
        });

        self.source_options = options;
        if self.source_options.is_empty() {
            self.source_list_state.select(None);
        } else if self.source_list_state.selected().is_none() {
            self.source_list_state.select(Some(0));
        }
    }

    pub fn selected_template(&self) -> Option<&PrintTemplate> {
        self.selected_template_index
            .and_then(|index| self.templates.get(index))
    }

    pub fn selected_target(&self) -> Option<&PrintTarget> {
        self.selected_target_index
            .and_then(|index| self.target_entries.get(index))
    }

    pub fn selected_array_path_and_table(&self) -> Option<(String, String)> {
        let target = self.selected_target()?;
        array_path_and_table(&target.path)
    }

    pub fn add_selected_array_row(
        &mut self,
        profile_name: String,
        table_name: String,
        record_id: i64,
        values: HashMap<String, String>,
    ) -> Result<String, String> {
        let Some((array_path, expected_table)) = self.selected_array_path_and_table() else {
            return Err("Select an array target like products[] before picking rows.".to_string());
        };
        if table_name != expected_table {
            return Err(format!(
                "Selected row is from table '{}', but '{}' expects '{}'.",
                table_name, array_path, expected_table
            ));
        }

        let rows = self.selected_array_rows.entry(array_path.clone()).or_default();
        if rows
            .iter()
            .any(|row| row.table_name == table_name && row.record_id == record_id)
        {
            return Ok(format!("{table_name}:{record_id} is already selected for {array_path}."));
        }

        rows.push(PrintSelectedRow {
            profile_name,
            table_name: table_name.clone(),
            record_id,
            values,
        });

        self.map_array_children_by_name(&array_path);
        Ok(format!("Added {table_name}:{record_id} to {array_path}."))
    }

    pub fn export_path(&self) -> Result<PathBuf, String> {
        let template = self
            .selected_template()
            .ok_or_else(|| "Select a print template before exporting.".to_string())?;
        match template.kind {
            PrintTemplateKind::Typst => {
                let sample_json = template
                    .sample_json_path
                    .as_ref()
                    .ok_or_else(|| "Selected template has no matching JSON file.".to_string())?;
                let stem = sample_json
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("print");
                Ok(sample_json.with_file_name(format!("{stem}.export.json")))
            }
            PrintTemplateKind::Text => {
                let stem = template
                    .template_path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("print");
                Ok(template.template_path.with_file_name(format!("{stem}.export.json")))
            }
        }
    }

    pub fn build_export_json(&self, app_state: &AppState) -> Result<Value, String> {
        let context = self
            .context
            .as_ref()
            .ok_or_else(|| "Open print from a form row before exporting.".to_string())?;
        let form = app_state
            .form_state_for_path_ref(&context.path)
            .ok_or_else(|| "Current form row is not loaded.".to_string())?;

        let mut root = Value::Object(Map::new());

        for target in self.target_entries.iter().filter(|target| target.mappable) {
            if array_child_path_and_field(&target.path).is_some() {
                continue;
            }
            if let Some(source) = self.mappings.get(&target.path) {
                let value = source_value(source, form, &target.value_type).unwrap_or(Value::Null);
                insert_path(&mut root, &target.path, value);
            }
        }

        let selected_array_paths = self
            .selected_array_rows
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        for array_path in selected_array_paths {
            let Some(rows) = self.selected_array_rows.get(&array_path) else {
                continue;
            };
            let row_values = rows
                .iter()
                .map(|row| {
                    let mut row_value = Value::Object(Map::new());
                    for target in self.target_entries.iter().filter(|target| target.mappable) {
                        let Some((target_array_path, field_path)) =
                            array_child_path_and_field(&target.path)
                        else {
                            continue;
                        };
                        if target_array_path != array_path {
                            continue;
                        }
                        let Some(source) = self.mappings.get(&target.path) else {
                            continue;
                        };
                        let value = match source {
                            PrintSource::SelectedArrayField { field, .. } => row
                                .values
                                .get(field)
                                .map(|value| typed_json_value(value, &target.value_type))
                                .unwrap_or(Value::Null),
                            other => source_value(other, form, &target.value_type)
                                .unwrap_or(Value::Null),
                        };
                        insert_path(&mut row_value, field_path, value);
                    }
                    row_value
                })
                .collect::<Vec<_>>();
            insert_path(&mut root, array_path.trim_end_matches("[]"), Value::Array(row_values));
        }

        Ok(root)
    }

    fn target_count(&self) -> usize {
        self.target_entries.len()
    }

    fn source_count(&self) -> usize {
        self.source_options.len()
    }

    fn apply_automatic_mappings(&mut self, form: &FormState) {
        let current_fields = form
            .fields
            .iter()
            .map(|field| field.data_key.as_str())
            .collect::<Vec<_>>();
        let related_rows = form
            .related_row_cache
            .iter()
            .filter_map(|(row_key, row)| {
                row_key
                    .split_once(':')
                    .map(|(table, _)| (row_key.as_str(), table, row))
            })
            .collect::<Vec<_>>();

        for target in &self.target_entries {
            if !target.mappable || self.mappings.contains_key(&target.path) {
                continue;
            }

            let Some((object, field)) = target_object_and_field(&target.path) else {
                continue;
            };

            if (object.is_empty() || object == form.table_name)
                && current_fields.iter().any(|candidate| *candidate == field)
            {
                self.mappings.insert(
                    target.path.clone(),
                    PrintSource::CurrentField {
                        field: field.to_string(),
                    },
                );
                continue;
            }

            if let Some((row_key, _table, _row)) = related_rows
                .iter()
                .find(|(_row_key, table, row)| *table == object && row.contains_key(field))
            {
                self.mappings.insert(
                    target.path.clone(),
                    PrintSource::RelatedField {
                        row: (*row_key).to_string(),
                        field: field.to_string(),
                    },
                );
            }
        }

        let selected_array_paths = self
            .selected_array_rows
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        for array_path in selected_array_paths {
            self.map_array_children_by_name(&array_path);
        }
    }

    fn map_array_children_by_name(&mut self, array_path: &str) {
        let Some(rows) = self.selected_array_rows.get(array_path) else {
            return;
        };
        if rows.is_empty() {
            return;
        }

        for target in &self.target_entries {
            if !target.mappable || self.mappings.contains_key(&target.path) {
                continue;
            }
            let Some((target_array_path, field)) = array_child_path_and_field(&target.path) else {
                continue;
            };
            if target_array_path != array_path {
                continue;
            }
            if rows.iter().any(|row| row.values.contains_key(field)) {
                self.mappings.insert(
                    target.path.clone(),
                    PrintSource::SelectedArrayField {
                        array_path: array_path.to_string(),
                        field: field.to_string(),
                    },
                );
            }
        }
    }

    fn selected_focus_item(focus: &FocusTarget, section: PrintSection) -> Option<usize> {
        match focus {
            FocusTarget::SectionItem { section: focused, item }
                if *focused == section as usize =>
            {
                Some(*item)
            }
            _ => None,
        }
    }
}

impl Focusable for PrintState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(PrintSection::Templates as usize)
            .section(PrintSection::Targets as usize)
            .section(PrintSection::Sources as usize)
            .button(PrintButton::Export.index())
            .button(PrintButton::Cancel.index())
            .build()
    }
}

impl Focusable for PrintPreviewState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut builder = PageFocusBuilder::new();
        if self.is_archive_index() {
            builder = builder.section(DOCUMENT_ARCHIVE_CATEGORIES_SECTION);
        } else if self.editing {
            builder = builder.canvas_fields(self.editor.data_provider().field_count());
            builder = builder.button(PrintPreviewButton::Save.index());
        } else {
            builder = builder.button(PrintPreviewButton::Edit.index());
        }
        builder
            .button(PrintPreviewButton::Close.index())
            .build()
    }
}

impl ActionHandler for PrintState {
    fn handle_action(
        &mut self,
        app_state: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select)) => {
                match focus {
                    FocusTarget::Section(section) => {
                        let item_count = match *section {
                            section if section == PrintSection::Templates as usize => {
                                self.templates.len()
                            }
                            section if section == PrintSection::Targets as usize => {
                                self.target_count()
                            }
                            section if section == PrintSection::Sources as usize => {
                                self.source_count()
                            }
                            _ => 0,
                        };
                        if item_count == 0 {
                            return Ok(PageActionResult::none());
                        }
                        Ok(PageActionResult::focus(FocusIntent::EnterSection { item_count }))
                    }
                    _ if Self::selected_focus_item(focus, PrintSection::Templates).is_some() => {
                        if let Some(index) = Self::selected_focus_item(focus, PrintSection::Templates)
                        {
                            self.select_template(index);
                            if self.target_count() > 0 {
                                let target_index = self.target_list_state.selected().unwrap_or(0);
                                self.target_list_state.select(Some(target_index));
                                return Ok(PageActionResult::focus(crate::focus_manager::focus_set(
                                    FocusTarget::SectionItem {
                                        section: PrintSection::Targets as usize,
                                        item: target_index,
                                    },
                                )));
                            }
                        }
                        Ok(PageActionResult::none())
                    }
                    _ if Self::selected_focus_item(focus, PrintSection::Targets).is_some() => {
                        if let Some(index) = Self::selected_focus_item(focus, PrintSection::Targets)
                        {
                            self.selected_target_index = Some(index);
                            self.target_list_state.select(Some(index));
                            self.refresh_sources(app_state);
                            if self
                                .selected_target()
                                .is_some_and(|target| target.mappable)
                                && self.source_count() > 0
                            {
                                let source_index = self.source_list_state.selected().unwrap_or(0);
                                self.source_list_state.select(Some(source_index));
                                return Ok(PageActionResult::focus(crate::focus_manager::focus_set(
                                    FocusTarget::SectionItem {
                                        section: PrintSection::Sources as usize,
                                        item: source_index,
                                    },
                                )));
                            }
                        }
                        Ok(PageActionResult::none())
                    }
                    _ if Self::selected_focus_item(focus, PrintSection::Sources).is_some() => {
                        let mut mapped = false;
                        if let Some(source_index) =
                            Self::selected_focus_item(focus, PrintSection::Sources)
                        {
                            let target_path = self
                                .selected_target()
                                .filter(|target| target.mappable)
                                .map(|target| target.path.clone());
                            if let (Some(target_path), Some(source)) =
                                (target_path, self.source_options.get(source_index))
                            {
                                self.mappings.insert(target_path, source.source.clone());
                                mapped = true;
                            }
                        }
                        if mapped {
                            let target_index = self
                                .selected_target_index
                                .or_else(|| self.target_list_state.selected())
                                .unwrap_or(0);
                            self.target_list_state.select(Some(target_index));
                            return Ok(PageActionResult::focus(crate::focus_manager::focus_set(
                                FocusTarget::SectionItem {
                                    section: PrintSection::Targets as usize,
                                    item: target_index,
                                },
                            )));
                        }
                        Ok(PageActionResult::none())
                    }
                    _ => Ok(PageActionResult::none()),
                }
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let button = match PrintButton::from_index(index) {
            Some(button) => button,
            None => return Ok(PageActionResult::none()),
        };

        match button {
            PrintButton::Export => Ok(PageActionResult::app(AppAction::RunPrintJsonExport)),
            PrintButton::Cancel => {
                let view = self
                    .context
                    .as_ref()
                    .map(|context| crate::buffer::AppView::Form(context.path.clone()))
                    .unwrap_or(crate::buffer::AppView::NonAdmin);
                Ok(PageActionResult::app(AppAction::Navigate(view)))
            }
        }
    }
}

impl ActionHandler for PrintPreviewState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        if !self.is_archive_index() {
            return Ok(PageActionResult::none());
        }

        match action {
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select)) => {
                match focus {
                    FocusTarget::Section(section)
                        if *section == DOCUMENT_ARCHIVE_CATEGORIES_SECTION =>
                    {
                        if self.archive_categories.is_empty() {
                            return Ok(PageActionResult::none());
                        }
                        Ok(PageActionResult::focus(FocusIntent::EnterSection {
                            item_count: self.archive_categories.len(),
                        }))
                    }
                    FocusTarget::SectionItem { section, item }
                        if *section == DOCUMENT_ARCHIVE_CATEGORIES_SECTION =>
                    {
                        if *item < self.archive_categories.len() {
                            self.open_latest_archive_entry(*item);
                            return Ok(PageActionResult::focus(crate::focus_manager::register_page(
                                self.focus_targets(),
                            )));
                        }
                        Ok(PageActionResult::none())
                    }
                    _ => Ok(PageActionResult::none()),
                }
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = PrintPreviewButton::from_index(index) else {
            return Ok(PageActionResult::none());
        };

        match button {
            PrintPreviewButton::Edit if !self.is_archive_index() => {
                self.editing = true;
                Ok(PageActionResult::focus(crate::focus_manager::register_page(
                    self.focus_targets(),
                )))
            }
            PrintPreviewButton::Save => Ok(PageActionResult::app(AppAction::SavePrintPreview)),
            PrintPreviewButton::Edit => Ok(PageActionResult::none()),
            PrintPreviewButton::Close => Ok(PageActionResult::app(AppAction::CloseCurrentBuffer)),
        }
    }
}

impl Default for PrintState {
    fn default() -> Self {
        Self::new(None)
    }
}

fn discover_templates(dir: &Path) -> Vec<PrintTemplate> {
    let mut templates = Vec::new();
    discover_typst_templates(dir, &mut templates);
    discover_text_templates(dir, &mut templates);
    templates.sort_by(|left, right| left.name.cmp(&right.name));
    templates
}

fn document_archive_categories(entries: &[DocumentArchiveEntry]) -> Vec<DocumentArchiveCategory> {
    let mut categories = Vec::<DocumentArchiveCategory>::new();

    for (entry_index, entry) in entries.iter().enumerate() {
        let label = archive_category_label(entry);
        let existing = categories.iter_mut().find(|category| {
            category.template_name == entry.template_name
                && category.template_kind == entry.template_kind
                && category.template_path == entry.template_path
        });
        if let Some(category) = existing {
            category.entry_indices.push(entry_index);
        } else {
            categories.push(DocumentArchiveCategory {
                label,
                template_name: entry.template_name.clone(),
                template_kind: entry.template_kind.clone(),
                template_path: entry.template_path.clone(),
                entry_indices: vec![entry_index],
            });
        }
    }

    for category in &mut categories {
        category.entry_indices.sort_by(|left, right| {
            let left = &entries[*left];
            let right = &entries[*right];
            right
                .updated_at
                .cmp(&left.updated_at)
                .then_with(|| right.version_number.cmp(&left.version_number))
                .then_with(|| right.snapshot_id.cmp(&left.snapshot_id))
        });
    }

    categories
}

fn archive_category_label(entry: &DocumentArchiveEntry) -> String {
    entry
        .template_name
        .clone()
        .or_else(|| {
            entry
                .template_path
                .as_ref()
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "Uncategorized documents".to_string())
}

#[cfg(feature = "typst")]
fn discover_typst_templates(dir: &Path, templates: &mut Vec<PrintTemplate>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    templates.extend(entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "typ"))
        .map(|typst_path| {
            let sample_json_path = typst_path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .map(|stem| dir.join(format!("{stem}.json")))
                .filter(|path| path.exists());
            let name = typst_path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("template.typ")
                .to_string();
            PrintTemplate {
                name,
                template_path: typst_path,
                kind: PrintTemplateKind::Typst,
                sample_json_path,
            }
        })
    );
}

#[cfg(not(feature = "typst"))]
fn discover_typst_templates(_dir: &Path, _templates: &mut Vec<PrintTemplate>) {}

#[cfg(feature = "text-template")]
fn discover_text_templates(dir: &Path, templates: &mut Vec<PrintTemplate>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    templates.extend(entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
        .map(|text_path| {
            let name = text_path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("template.txt")
                .to_string();
            PrintTemplate {
                name,
                template_path: text_path,
                kind: PrintTemplateKind::Text,
                sample_json_path: None,
            }
        })
    );
}

#[cfg(not(feature = "text-template"))]
fn discover_text_templates(_dir: &Path, _templates: &mut Vec<PrintTemplate>) {}

fn load_targets_for_template(template: &PrintTemplate) -> Vec<PrintTarget> {
    match template.kind {
        PrintTemplateKind::Typst => template
            .sample_json_path
            .as_ref()
            .map(|path| load_targets_from_json(path))
            .unwrap_or_default(),
        PrintTemplateKind::Text => load_targets_from_text_template(&template.template_path),
    }
}

fn load_targets_from_json(path: &Path) -> Vec<PrintTarget> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };

    let mut targets = Vec::new();
    collect_targets(&value, "", 0, &mut targets);
    targets
}

#[cfg(feature = "text-template")]
fn load_targets_from_text_template(path: &Path) -> Vec<PrintTarget> {
    std::fs::read_to_string(path)
        .map(|text| {
            crate::text_template::target_paths(&text)
                .into_iter()
                .map(|path| PrintTarget {
                    depth: path.matches('.').count(),
                    path,
                    value_type: "string".to_string(),
                    mappable: true,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

#[cfg(not(feature = "text-template"))]
fn load_targets_from_text_template(_path: &Path) -> Vec<PrintTarget> {
    Vec::new()
}

fn collect_targets(value: &Value, path: &str, depth: usize, out: &mut Vec<PrintTarget>) {
    match value {
        Value::Object(map) => {
            if !path.is_empty() {
                out.push(PrintTarget {
                    path: path.to_string(),
                    value_type: "object".to_string(),
                    depth,
                    mappable: false,
                });
            }
            let mut keys = map.keys().collect::<Vec<_>>();
            keys.sort();
            for key in keys {
                let next_path = if path.is_empty() {
                    key.to_string()
                } else {
                    format!("{path}.{key}")
                };
                if let Some(child) = map.get(key) {
                    collect_targets(child, &next_path, depth + usize::from(!path.is_empty()), out);
                }
            }
        }
        Value::Array(items) => {
            let array_path = format!("{path}[]");
            out.push(PrintTarget {
                path: array_path.clone(),
                value_type: "array".to_string(),
                depth,
                mappable: false,
            });
            if let Some(first) = items.first() {
                collect_targets(first, &array_path, depth + 1, out);
            }
        }
        Value::String(_) => push_leaf(path, depth, "string", out),
        Value::Number(_) => push_leaf(path, depth, "number", out),
        Value::Bool(_) => push_leaf(path, depth, "bool", out),
        Value::Null => push_leaf(path, depth, "null", out),
    }
}

fn push_leaf(path: &str, depth: usize, value_type: &str, out: &mut Vec<PrintTarget>) {
    out.push(PrintTarget {
        path: path.to_string(),
        value_type: value_type.to_string(),
        depth,
        mappable: true,
    });
}

fn target_object_and_field(path: &str) -> Option<(String, &str)> {
    let mut parts = path.rsplitn(2, '.');
    let field = parts.next()?;
    let object = parts
        .next()
        .map(|object| object.trim_end_matches("[]").to_string())
        .unwrap_or_default();
    Some((object, field))
}

fn source_value(source: &PrintSource, form: &FormState, value_type: &str) -> Option<Value> {
    match source {
        PrintSource::CurrentField { field } => form
            .fields
            .iter()
            .position(|definition| definition.data_key == *field)
            .and_then(|index| form.values.get(index))
            .map(|value| typed_json_value(value, value_type)),
        PrintSource::RelatedField { row, field } => form
            .related_row_cache
            .get(row)
            .and_then(|values| values.get(field))
            .map(|value| typed_json_value(value, value_type)),
        PrintSource::SelectedArrayField { .. } => None,
        PrintSource::Constant { value } => Some(typed_json_value(value, value_type)),
        PrintSource::Empty => Some(Value::Null),
    }
}

fn typed_json_value(value: &str, value_type: &str) -> Value {
    match value_type {
        "number" => value
            .parse::<i64>()
            .map(|number| Value::Number(number.into()))
            .or_else(|_| {
                value
                    .parse::<f64>()
                    .ok()
                    .and_then(serde_json::Number::from_f64)
                    .map(Value::Number)
                    .ok_or(())
            })
            .unwrap_or_else(|_| Value::String(value.to_string())),
        "bool" => value
            .parse::<bool>()
            .map(Value::Bool)
            .unwrap_or_else(|_| Value::String(value.to_string())),
        "null" => Value::Null,
        _ => Value::String(value.to_string()),
    }
}

fn insert_path(root: &mut Value, path: &str, value: Value) {
    let parts = path.split('.').collect::<Vec<_>>();
    insert_parts(root, &parts, value);
}

fn insert_parts(current: &mut Value, parts: &[&str], value: Value) {
    if parts.is_empty() {
        *current = value;
        return;
    }

    if !current.is_object() {
        *current = Value::Object(Map::new());
    }

    let Some(object) = current.as_object_mut() else {
        return;
    };

    if parts.len() == 1 {
        object.insert(parts[0].to_string(), value);
        return;
    }

    let next = object
        .entry(parts[0].to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    insert_parts(next, &parts[1..], value);
}

fn array_path_and_table(path: &str) -> Option<(String, String)> {
    if let Some(prefix) = path.strip_suffix("[]") {
        return Some((path.to_string(), prefix.to_string()));
    }

    let (array_path, _) = array_child_path_and_field(path)?;
    let table = array_path.strip_suffix("[]")?.to_string();
    Some((array_path.to_string(), table))
}

fn array_child_path_and_field(path: &str) -> Option<(&str, &str)> {
    let array_end = path.find("[].")?;
    let field = &path[array_end + 3..];
    let array_path = &path[..array_end + 2];
    Some((array_path, field))
}
