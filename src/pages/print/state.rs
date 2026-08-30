use crate::buffer::{DocumentArchiveEntry, PrintContext, PrintPreviewData};
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::ResolvedAction;
use crate::pages::forms::FormState;
use crate::state::app::state::AppState;
use common::proto::komp_ac::document_data::TypstTemplateVersion;
use common::proto::komp_ac::table_definition::ProfileTreeResponse;
use common::relationship::{RelationshipLink, resolve_relationship_path};
use ratatui::widgets::ListState;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tui_pages::canvas::{DataProvider, FormEditor};
use tui_pages::define_buttons;

define_buttons!(PrintButton { Export, Cancel });
define_buttons!(PrintPreviewButton { Edit, Save, Close });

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
    pub template_version_id: Option<i64>,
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
struct PrintRelationshipHop {
    from_table: String,
    to_table: String,
    fk_column: String,
    to_parent: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DirectSourceResolution {
    None,
    NotConnected {
        table: String,
        column: String,
    },
    Ambiguous,
    Unique {
        table: String,
        column: String,
        path: Vec<PrintRelationshipHop>,
    },
}

impl DirectSourceResolution {
    fn note(&self) -> Option<String> {
        match self {
            Self::None | Self::Unique { .. } => None,
            Self::NotConnected { table, column } => {
                Some(format!("not connected: {table}.{column}"))
            }
            Self::Ambiguous => Some("ambiguous FK connection; map manually".to_string()),
        }
    }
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
    pub mapping_notes: HashMap<String, String>,
    connected_targets: HashSet<String>,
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
}

impl PrintPreviewState {
    pub fn new(data: PrintPreviewData) -> Self {
        let mut data = data;
        if data.is_documents_index() {
            load_latest_archive_entry(&mut data);
        }
        let editor = FormEditor::new(PrintPreviewFormState::from_json_text(&data.data_json));
        let output_spans = preview_output_spans(&data);
        Self {
            data,
            editing: false,
            editor,
            output_spans,
        }
    }

    pub fn is_archive_index(&self) -> bool {
        self.data.is_documents_index()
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

    pub(crate) fn replace_with_archive_entry(&mut self, entry: DocumentArchiveEntry) {
        load_archive_entry(&mut self.data, entry);
        self.editor = FormEditor::new(PrintPreviewFormState::from_json_text(&self.data.data_json));
        self.refresh_output_spans();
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
            PrintPreviewValueKind::Number => {
                serde_json::from_str::<serde_json::Number>(&self.value)
                    .map(Value::Number)
                    .unwrap_or_else(|_| Value::String(self.value.clone()))
            }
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
        let local_templates = crate::config::storage::ClientPaths::discover()
            .map(|paths| discover_templates(&paths.print_templates_dir()))
            .unwrap_or_default();
        let templates = context
            .as_ref()
            .map(|context| {
                enabled_templates(&context.enabled_typst_templates, &local_templates)
            })
            .unwrap_or(local_templates);
        let mut state = Self {
            context,
            templates,
            selected_template_index: None,
            target_entries: Vec::new(),
            selected_target_index: None,
            source_options: Vec::new(),
            mappings: HashMap::new(),
            mapping_notes: HashMap::new(),
            connected_targets: HashSet::new(),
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
        self.mapping_notes.clear();
        self.connected_targets.clear();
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
                                label: format!("{array_path}[{}].{field} = {value}", row.record_id),
                                source: PrintSource::SelectedArrayField {
                                    array_path: array_path.clone(),
                                    field: field.clone(),
                                },
                            });
                        }
                    }
                }
                self.apply_automatic_mappings(form, app_state);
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

    pub fn unresolved_target_count(&self) -> usize {
        self.target_entries
            .iter()
            .filter(|target| target.mappable && !self.mappings.contains_key(&target.path))
            .count()
    }

    pub fn unresolved_target_data_menu(&self) -> Option<(String, Vec<(String, String)>)> {
        let rows = self
            .target_entries
            .iter()
            .filter(|target| {
                target.mappable
                    && !self.mappings.contains_key(&target.path)
                    && !self.connected_targets.contains(&target.path)
            })
            .map(|target| {
                let value = self
                    .mapping_notes
                    .get(&target.path)
                    .cloned()
                    .unwrap_or_else(|| target.value_type.clone());
                (target.path.clone(), value)
            })
            .collect::<Vec<_>>();

        (!rows.is_empty()).then(|| ("Unconnected print fields".to_string(), rows))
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
        if let Some(context) = self.context.as_ref() {
            let parent_key = format!("{}_id", context.table_name);
            if let Some(parent_id) = values.get(&parent_key) {
                let connected = parent_id
                    .parse::<i64>()
                    .is_ok_and(|parent_id| parent_id == context.row_id);
                if !connected {
                    return Err(format!(
                        "Selected {table_name}:{record_id} is not connected to {}:{} through {parent_key}.",
                        context.table_name, context.row_id
                    ));
                }
            }
        }

        let rows = self
            .selected_array_rows
            .entry(array_path.clone())
            .or_default();
        if rows
            .iter()
            .any(|row| row.table_name == table_name && row.record_id == record_id)
        {
            return Ok(format!(
                "{table_name}:{record_id} is already selected for {array_path}."
            ));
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
                Ok(template
                    .template_path
                    .with_file_name(format!("{stem}.export.json")))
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

        let mut root = self
            .selected_template()
            .filter(|template| template.kind == PrintTemplateKind::Typst)
            .and_then(|template| template.sample_json_path.as_ref())
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or_else(|| Value::Object(Map::new()));

        if self
            .selected_template()
            .is_some_and(|template| template.kind == PrintTemplateKind::Text)
        {
            for target in self.target_entries.iter().filter(|target| target.mappable) {
                if array_child_path_and_field(&target.path).is_none() {
                    insert_path(&mut root, &target.path, Value::Null);
                }
            }
        }

        for target in self.target_entries.iter().filter(|target| target.mappable) {
            if array_child_path_and_field(&target.path).is_some() {
                continue;
            }
            if let Some(source) = self.mappings.get(&target.path) {
                let value = source_value(source, form, &target.value_type).unwrap_or(Value::Null);
                insert_path(&mut root, &target.path, value);
            }
        }

        let selected_array_paths = self.selected_array_rows.keys().cloned().collect::<Vec<_>>();
        for array_path in selected_array_paths {
            let Some(rows) = self.selected_array_rows.get(&array_path) else {
                continue;
            };
            let row_prototype = array_row_prototype(&root, &array_path)
                .unwrap_or_else(|| Value::Object(Map::new()));
            let row_values =
                rows.iter()
                    .map(|row| {
                        let mut row_value = row_prototype.clone();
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
            insert_path(
                &mut root,
                array_path.trim_end_matches("[]"),
                Value::Array(row_values),
            );
        }

        Ok(root)
    }

    fn target_count(&self) -> usize {
        self.target_entries.len()
    }

    fn source_count(&self) -> usize {
        self.source_options.len()
    }

    fn apply_automatic_mappings(&mut self, form: &FormState, app_state: &AppState) {
        for target in &self.target_entries {
            if !target.mappable || self.mappings.contains_key(&target.path) {
                continue;
            }
            self.connected_targets.remove(&target.path);
            let resolution = direct_source_for_target(
                &app_state.profile_tree,
                &form.profile_name,
                &form.table_name,
                &target.path,
            );
            let (table, column, path) = match resolution {
                DirectSourceResolution::Unique {
                    table,
                    column,
                    path,
                } => {
                    self.connected_targets.insert(target.path.clone());
                    (table, column, path)
                }
                other => {
                    if let Some(note) = other.note() {
                        self.mapping_notes.insert(target.path.clone(), note);
                    }
                    continue;
                }
            };
            if path.is_empty() {
                if form.fields.iter().any(|field| field.data_key == column) {
                    self.mappings.insert(
                        target.path.clone(),
                        PrintSource::CurrentField { field: column },
                    );
                    self.mapping_notes
                        .insert(target.path.clone(), "automatic: current row".to_string());
                }
                continue;
            }
            if path.iter().any(|hop| !hop.to_parent) {
                self.mapping_notes.insert(
                    target.path.clone(),
                    format!("connected to {table}.{column}; select child rows"),
                );
                continue;
            }
            let related = form.related_row_cache.iter().find(|(row_key, row)| {
                row_key
                    .split_once(':')
                    .is_some_and(|(candidate, _)| candidate == table)
                    && row.contains_key(&column)
            });
            if let Some((row_key, _)) = related {
                self.mappings.insert(
                    target.path.clone(),
                    PrintSource::RelatedField {
                        row: row_key.clone(),
                        field: column.clone(),
                    },
                );
                self.mapping_notes.insert(
                    target.path.clone(),
                    format!("automatic via {}", path_label(&path)),
                );
            } else {
                self.mapping_notes.insert(
                    target.path.clone(),
                    format!("connected to {table}.{column}, but the parent row is not loaded"),
                );
            }
        }

        let selected_array_paths = self.selected_array_rows.keys().cloned().collect::<Vec<_>>();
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
            let Some((target_array_path, fallback_field)) =
                array_child_path_and_field(&target.path)
            else {
                continue;
            };
            if target_array_path != array_path {
                continue;
            }
            let field = fallback_field;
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
            FocusTarget::SectionItem {
                section: focused,
                item,
            } if *focused == section as usize => Some(*item),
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
        if self.editing {
            builder = builder.canvas_fields(self.editor.data_provider().field_count());
            builder = builder.button(PrintPreviewButton::Save.index());
        } else if !self.is_archive_index() {
            builder = builder.button(PrintPreviewButton::Edit.index());
        }
        builder.button(PrintPreviewButton::Close.index()).build()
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
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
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
                            return Ok(PageActionResult::unhandled());
                        }
                        Ok(PageActionResult::focus(FocusIntent::EnterSection {
                            item_count,
                        }))
                    }
                    _ if Self::selected_focus_item(focus, PrintSection::Templates).is_some() => {
                        if let Some(index) =
                            Self::selected_focus_item(focus, PrintSection::Templates)
                        {
                            self.select_template(index);
                            if self.target_count() > 0 {
                                let target_index = self.target_list_state.selected().unwrap_or(0);
                                self.target_list_state.select(Some(target_index));
                                return Ok(PageActionResult::focus(
                                    crate::focus_manager::focus_set(FocusTarget::SectionItem {
                                        section: PrintSection::Targets as usize,
                                        item: target_index,
                                    }),
                                ));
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
                            if self.selected_target().is_some_and(|target| target.mappable)
                                && self.source_count() > 0
                            {
                                let source_index = self.source_list_state.selected().unwrap_or(0);
                                self.source_list_state.select(Some(source_index));
                                return Ok(PageActionResult::focus(
                                    crate::focus_manager::focus_set(FocusTarget::SectionItem {
                                        section: PrintSection::Sources as usize,
                                        item: source_index,
                                    }),
                                ));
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
                    _ => Ok(PageActionResult::unhandled()),
                }
            }
            _ => Ok(PageActionResult::unhandled()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let button = match PrintButton::from_index(index) {
            Some(button) => button,
            None => return Ok(PageActionResult::unhandled()),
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
        _focus: &FocusTarget,
        _action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        Ok(PageActionResult::unhandled())
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        let Some(button) = PrintPreviewButton::from_index(index) else {
            return Ok(PageActionResult::unhandled());
        };

        match button {
            PrintPreviewButton::Edit if !self.is_archive_index() => {
                self.editing = true;
                Ok(PageActionResult::focus(
                    crate::focus_manager::register_page(self.focus_targets()),
                ))
            }
            PrintPreviewButton::Save => Ok(PageActionResult::app(AppAction::SavePrintPreview)),
            PrintPreviewButton::Edit => Ok(PageActionResult::none()),
            PrintPreviewButton::Close => Ok(PageActionResult::app(AppAction::CloseCurrentBuffer)),
        }
    }
}

pub(crate) fn load_latest_archive_entry(data: &mut PrintPreviewData) {
    let Some(entry) = data
        .archive_entries
        .iter()
        .max_by(|left, right| {
            left.updated_at
                .cmp(&right.updated_at)
                .then_with(|| left.version_number.cmp(&right.version_number))
                .then_with(|| left.snapshot_id.cmp(&right.snapshot_id))
        })
        .cloned()
    else {
        return;
    };

    load_archive_entry(data, entry);
}

pub(crate) fn load_archive_entry(data: &mut PrintPreviewData, entry: DocumentArchiveEntry) {
    data.context = None;
    data.document_run_id = entry.document_run_id;
    data.schema_id = entry.schema_id;
    data.version_number = entry.version_number;
    data.source_records = entry.source_records;
    data.template_name = entry.template_name;
    data.template_kind = entry.template_kind;
    data.template_path = entry.template_path;
    data.data_json = entry.data_json;
    let export_json = serde_json::from_str::<Value>(&data.data_json).unwrap_or(Value::Null);
    match crate::pages::print::logic::render_preview_output_from_data(data, &export_json) {
        Ok((rendered_output, output_path)) => {
            data.rendered_output = rendered_output;
            data.output_path = output_path;
        }
        Err(error) => {
            data.rendered_output = error;
            data.output_path = None;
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

#[cfg(feature = "typst-template")]
fn discover_typst_templates(dir: &Path, templates: &mut Vec<PrintTemplate>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    templates.extend(
        entries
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
                    template_version_id: None,
                }
            }),
    );
}

#[cfg(not(feature = "typst-template"))]
fn discover_typst_templates(_dir: &Path, _templates: &mut Vec<PrintTemplate>) {}

#[cfg(feature = "text-template")]
fn discover_text_templates(dir: &Path, templates: &mut Vec<PrintTemplate>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    templates.extend(
        entries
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
                    template_version_id: None,
                }
            }),
    );
}

#[cfg(not(feature = "text-template"))]
fn discover_text_templates(_dir: &Path, _templates: &mut Vec<PrintTemplate>) {}

fn enabled_templates(
    enabled: &[TypstTemplateVersion],
    local_templates: &[PrintTemplate],
) -> Vec<PrintTemplate> {
    let mut templates = enabled
        .iter()
        .map(|version| {
            let local = local_templates.iter().find(|template| {
                template.kind == PrintTemplateKind::Typst
                    && (template.name == version.template_name
                        || template
                            .template_path
                            .file_stem()
                            .and_then(|stem| stem.to_str())
                            .is_some_and(|stem| stem == version.template_name))
            });
            PrintTemplate {
                name: version.template_name.clone(),
                template_path: local
                    .map(|template| template.template_path.clone())
                    .unwrap_or_else(|| PathBuf::from(&version.template_name)),
                kind: PrintTemplateKind::Typst,
                sample_json_path: local.and_then(|template| template.sample_json_path.clone()),
                template_version_id: Some(version.id),
            }
        })
        .collect::<Vec<_>>();
    templates.sort_by(|left, right| left.name.cmp(&right.name));
    templates
}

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
                    collect_targets(
                        child,
                        &next_path,
                        depth + usize::from(!path.is_empty()),
                        out,
                    );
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

fn direct_source_for_target(
    profile_tree: &ProfileTreeResponse,
    profile_name: &str,
    current_table: &str,
    target_path: &str,
) -> DirectSourceResolution {
    let Some((table_name, column_name)) = target_table_and_column(target_path) else {
        return DirectSourceResolution::None;
    };
    let Some(profile) = profile_tree
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
    else {
        return DirectSourceResolution::None;
    };
    if !profile.tables.iter().any(|table| table.name == table_name) {
        return DirectSourceResolution::None;
    }
    let links = profile
        .tables
        .iter()
        .flat_map(|table| {
            table
                .depends_on
                .iter()
                .map(move |dependency| {
                    (
                        table.name.clone(),
                        dependency.table_name.clone(),
                        dependency.column_name.clone(),
                    )
                })
        })
        .collect::<Vec<_>>();
    match shortest_print_path(current_table, &table_name, &links) {
        PrintPathResolution::Unique(path) => DirectSourceResolution::Unique {
            table: table_name,
            column: column_name,
            path,
        },
        PrintPathResolution::Ambiguous => DirectSourceResolution::Ambiguous,
        PrintPathResolution::Missing => DirectSourceResolution::NotConnected {
            table: table_name,
            column: column_name,
        },
    }
}

fn target_table_and_column(target_path: &str) -> Option<(String, String)> {
    let mut parts = target_path.split('.');
    let table_part = parts.next()?;
    let table = table_part.strip_suffix("[]").unwrap_or(table_part);
    let column = parts.next()?;
    if parts.next().is_some() || table.is_empty() || column.is_empty() || column.contains("[]") {
        return None;
    }
    Some((table.to_string(), column.to_string()))
}

enum PrintPathResolution {
    Missing,
    Ambiguous,
    Unique(Vec<PrintRelationshipHop>),
}

fn shortest_print_path(
    start: &str,
    end: &str,
    links: &[(String, String, String)],
) -> PrintPathResolution {
    let links = links
        .iter()
        .map(|(source_table, target_table, fk_column)| RelationshipLink {
            source_table: source_table.clone(),
            target_table: target_table.clone(),
            fk_column: fk_column.clone(),
        })
        .collect::<Vec<_>>();
    match resolve_relationship_path(start, end, &links) {
        Ok(path) => PrintPathResolution::Unique(
            path.into_iter()
                .map(|hop| PrintRelationshipHop {
                    to_parent: hop.fk_source_table == hop.from_table,
                    from_table: hop.from_table,
                    to_table: hop.to_table,
                    fk_column: hop.fk_column,
                })
                .collect(),
        ),
        Err(message) if message.starts_with("Multiple equally short FK paths") => {
            PrintPathResolution::Ambiguous
        }
        Err(_) => PrintPathResolution::Missing,
    }
}

fn path_label(path: &[PrintRelationshipHop]) -> String {
    path.iter()
        .map(|hop| format!("{}.{}", hop.from_table, hop.fk_column))
        .collect::<Vec<_>>()
        .join(" -> ")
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

fn array_row_prototype(root: &Value, array_path: &str) -> Option<Value> {
    let mut current = root;
    for part in array_path.trim_end_matches("[]").split('.') {
        current = current.as_object()?.get(part)?;
    }
    current.as_array()?.first().cloned()
}

#[cfg(test)]
mod relationship_tests {
    use super::{
        DirectSourceResolution, PrintPathResolution, PrintState, PrintTarget, PrintTemplate,
        PrintTemplateKind, array_row_prototype, direct_source_for_target, enabled_templates,
        shortest_print_path, target_table_and_column,
    };
    use common::proto::komp_ac::document_data::TypstTemplateVersion;
    use common::proto::komp_ac::table_definition::{
        ProfileTreeResponse,
        profile_tree_response::{Dependency, Profile, Table},
    };
    use std::collections::HashMap;
    use std::path::PathBuf;

    #[test]
    fn enabled_server_templates_populate_the_picker_with_version_ids() {
        let local_templates = vec![PrintTemplate {
            name: "invoice.typ".to_string(),
            template_path: PathBuf::from("/templates/invoice.typ"),
            kind: PrintTemplateKind::Typst,
            sample_json_path: Some(PathBuf::from("/templates/invoice.json")),
            template_version_id: None,
        }];
        let enabled = vec![
            TypstTemplateVersion {
                id: 17,
                template_name: "invoice".to_string(),
                ..Default::default()
            },
            TypstTemplateVersion {
                id: 23,
                template_name: "receipt".to_string(),
                ..Default::default()
            },
        ];

        let templates = enabled_templates(&enabled, &local_templates);

        assert_eq!(templates.len(), 2);
        assert_eq!(templates[0].name, "invoice");
        assert_eq!(templates[0].template_version_id, Some(17));
        assert_eq!(
            templates[0].sample_json_path,
            Some(PathBuf::from("/templates/invoice.json"))
        );
        assert_eq!(templates[1].name, "receipt");
        assert_eq!(templates[1].template_version_id, Some(23));
    }

    fn table(name: &str, parents: &[&str]) -> Table {
        Table {
            id: 0,
            name: name.to_string(),
            // These fixtures name each link after the table it points at.
            depends_on: parents
                .iter()
                .map(|parent| Dependency {
                    table_name: (*parent).to_string(),
                    column_name: (*parent).to_string(),
                })
                .collect(),
            row_display_columns: vec!["id".to_string()],
            table_kind: "dynamic".to_string(),
            global: false,
            profile_name: "test_profile".to_string(),
        }
    }

    fn tree(tables: Vec<Table>) -> ProfileTreeResponse {
        ProfileTreeResponse {
            shared_profile_name: "__global".to_string(),
            profiles: vec![Profile {
                name: "sales".to_string(),
                tables,
            }],
        }
    }

    #[test]
    fn classifies_child_to_parent_as_automatic() {
        let tree = tree(vec![
            table("customer", &[]),
            table("invoice", &["customer"]),
        ]);

        let resolution = direct_source_for_target(&tree, "sales", "invoice", "customer.name");

        let DirectSourceResolution::Unique {
            table,
            column,
            path,
        } = resolution
        else {
            panic!("expected unique parent source");
        };
        assert_eq!(table, "customer");
        assert_eq!(column, "name");
        assert_eq!(path.len(), 1);
        assert!(path[0].to_parent);
        assert_eq!(path[0].fk_column, "customer");
    }

    #[test]
    fn classifies_parent_to_children_as_selection_required() {
        let tree = tree(vec![table("invoice", &[]), table("products", &["invoice"])]);

        let resolution =
            direct_source_for_target(&tree, "sales", "invoice", "products[].description");

        let DirectSourceResolution::Unique {
            table,
            column,
            path,
        } = resolution
        else {
            panic!("expected unique child source");
        };
        assert_eq!(table, "products");
        assert_eq!(column, "description");
        assert_eq!(path.len(), 1);
        assert!(!path[0].to_parent);
        assert_eq!(path[0].fk_column, "invoice");
    }

    #[test]
    fn rejects_equally_short_ambiguous_paths() {
        let links = vec![
            ("invoice".to_string(), "buyer".to_string(), "buyer".to_string()),
            (
                "invoice".to_string(),
                "seller".to_string(),
                "seller".to_string(),
            ),
            (
                "buyer".to_string(),
                "country".to_string(),
                "country".to_string(),
            ),
            (
                "seller".to_string(),
                "country".to_string(),
                "country".to_string(),
            ),
        ];

        assert!(matches!(
            shortest_print_path("invoice", "country", &links),
            PrintPathResolution::Ambiguous
        ));
    }

    #[test]
    fn reports_direct_but_unconnected_source() {
        let tree = tree(vec![table("invoice", &[]), table("warehouse", &[])]);

        assert!(matches!(
            direct_source_for_target(&tree, "sales", "invoice", "warehouse.name"),
            DirectSourceResolution::NotConnected { .. }
        ));
    }

    #[test]
    fn array_picker_uses_table_from_json_path() {
        let mut state = PrintState::new(None);
        state.target_entries = vec![PrintTarget {
            path: "products[].name".to_string(),
            value_type: "string".to_string(),
            depth: 1,
            mappable: true,
        }];
        state.selected_target_index = Some(0);

        assert_eq!(
            state.selected_array_path_and_table(),
            Some(("products[]".to_string(), "products".to_string()))
        );
    }

    #[test]
    fn parses_only_table_column_target_paths() {
        assert_eq!(
            target_table_and_column("invoice.number"),
            Some(("invoice".to_string(), "number".to_string()))
        );
        assert_eq!(
            target_table_and_column("products[].name"),
            Some(("products".to_string(), "name".to_string()))
        );
        assert_eq!(target_table_and_column("invoice.address.street"), None);
        assert_eq!(target_table_and_column("number"), None);
    }

    #[test]
    fn selected_rows_keep_unresolved_sample_fields_for_final_editing() {
        let sample = serde_json::json!({
            "products": [{"name": "", "manual_note": "adjust me"}]
        });

        assert_eq!(
            array_row_prototype(&sample, "products[]"),
            Some(serde_json::json!({"name": "", "manual_note": "adjust me"}))
        );
    }

    #[test]
    fn unresolved_count_only_includes_unmapped_leaf_targets() {
        let mut state = PrintState::new(None);
        state.target_entries = vec![
            PrintTarget {
                path: "invoice".to_string(),
                value_type: "object".to_string(),
                depth: 0,
                mappable: false,
            },
            PrintTarget {
                path: "invoice.number".to_string(),
                value_type: "string".to_string(),
                depth: 1,
                mappable: true,
            },
            PrintTarget {
                path: "customer.name".to_string(),
                value_type: "string".to_string(),
                depth: 1,
                mappable: true,
            },
        ];
        state.mappings.insert(
            "invoice.number".to_string(),
            super::PrintSource::CurrentField {
                field: "number".to_string(),
            },
        );

        assert_eq!(state.unresolved_target_count(), 1);
    }

    #[test]
    fn only_unmapped_and_unconnected_targets_are_exposed_for_the_data_menu() {
        let mut state = PrintState::new(None);
        state.target_entries = vec![
            PrintTarget {
                path: "invoice.number".to_string(),
                value_type: "string".to_string(),
                depth: 1,
                mappable: true,
            },
            PrintTarget {
                path: "manual_note".to_string(),
                value_type: "string".to_string(),
                depth: 0,
                mappable: true,
            },
            PrintTarget {
                path: "items[].name".to_string(),
                value_type: "string".to_string(),
                depth: 1,
                mappable: true,
            },
            PrintTarget {
                path: "invoice".to_string(),
                value_type: "object".to_string(),
                depth: 0,
                mappable: false,
            },
        ];
        state.mapping_notes.insert(
            "invoice.number".to_string(),
            "not connected: invoice.number".to_string(),
        );
        state.mapping_notes.insert(
            "items[].name".to_string(),
            "connected to items.name; select child rows".to_string(),
        );
        state.connected_targets.insert("items[].name".to_string());
        assert_eq!(
            state.unresolved_target_data_menu(),
            Some((
                "Unconnected print fields".to_string(),
                vec![
                    (
                        "invoice.number".to_string(),
                        "not connected: invoice.number".to_string()
                    ),
                    ("manual_note".to_string(), "string".to_string())
                ]
            ))
        );

        state
            .mappings
            .insert("invoice.number".to_string(), super::PrintSource::Empty);
        assert_eq!(
            state.unresolved_target_data_menu(),
            Some((
                "Unconnected print fields".to_string(),
                vec![("manual_note".to_string(), "string".to_string())]
            ))
        );

        state
            .mappings
            .insert("manual_note".to_string(), super::PrintSource::Empty);
        assert_eq!(state.unresolved_target_data_menu(), None);
    }

    #[test]
    fn array_target_accepts_multiple_child_rows_for_typst_loops() {
        let mut state = PrintState::new(None);
        state.target_entries = vec![PrintTarget {
            path: "products[].name".to_string(),
            value_type: "string".to_string(),
            depth: 1,
            mappable: true,
        }];
        state.selected_target_index = Some(0);

        for (record_id, name) in [(10, "A"), (11, "B")] {
            state
                .add_selected_array_row(
                    "sales".to_string(),
                    "products".to_string(),
                    record_id,
                    HashMap::from([("name".to_string(), name.to_string())]),
                )
                .unwrap();
        }

        let rows = state.selected_array_rows.get("products[]").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].record_id, 10);
        assert_eq!(rows[1].record_id, 11);
        assert_eq!(state.unresolved_target_count(), 0);
    }
}
