use crate::buffer::{DocumentArchiveEntry, PrintContext, PrintPreviewData};
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::ResolvedAction;
use crate::pages::forms::FormState;
use crate::state::app::state::AppState;
use common::proto::komp_ac::document_data::DocumentTemplateVersion;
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
    pub field_paths: Vec<String>,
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

impl crate::pages::widgets::PageCanvasWidgets for PrintPreviewState {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0 && self.editing)
            .then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0 && self.editing)
            .then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
    }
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

include!("preview_data.rs");

include!("state/workflow.rs");
impl Focusable for PrintState {
    fn section_item_count(&self, _app_state: &crate::state::app::state::AppState, section: usize) -> usize {
        match section {
            section if section == crate::pages::print::state::PrintSection::Templates as usize => {
                self.templates.len()
            }
            section if section == crate::pages::print::state::PrintSection::Targets as usize => {
                self.target_entries.len()
            }
            section if section == crate::pages::print::state::PrintSection::Sources as usize => {
                self.source_options.len()
            }
            _ => 0,
        }
    }

    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .section(PrintSection::Templates as usize)
            .section(PrintSection::Targets as usize)
            .section(PrintSection::Sources as usize)
            .button(PrintButton::Export.into())
            .button(PrintButton::Cancel.into())
            .build()
    }
}

impl Focusable for PrintPreviewState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut builder = PageFocusBuilder::new();
        if self.editing {
            builder = builder.canvas_fields(self.editor.data_provider().field_count());
            builder = builder.button(PrintPreviewButton::Save.into());
        } else if !self.is_archive_index() {
            builder = builder.button(PrintPreviewButton::Edit.into());
        }
        builder.button(PrintPreviewButton::Close.into()).build()
    }
}

impl ActionHandler for PrintState {
    fn handle_action(
        &mut self,
        app_state: &AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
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
                            return Ok(PageOutcome::continue_routing());
                        }
                        Ok(crate::executor::handler::focus(FocusIntent::EnterSection {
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
                                return Ok(crate::executor::handler::focus(
                                    crate::focus_manager::focus_set(FocusTarget::SectionItem {
                                        section: PrintSection::Targets as usize,
                                        item: target_index,
                                    }),
                                ));
                            }
                        }
                        Ok(PageOutcome::none())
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
                                return Ok(crate::executor::handler::focus(
                                    crate::focus_manager::focus_set(FocusTarget::SectionItem {
                                        section: PrintSection::Sources as usize,
                                        item: source_index,
                                    }),
                                ));
                            }
                        }
                        Ok(PageOutcome::none())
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
                            return Ok(crate::executor::handler::focus(crate::focus_manager::focus_set(
                                FocusTarget::SectionItem {
                                    section: PrintSection::Targets as usize,
                                    item: target_index,
                                },
                            )));
                        }
                        Ok(PageOutcome::none())
                    }
                    _ => Ok(PageOutcome::continue_routing()),
                }
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::Print(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            PrintButton::Export => Ok(crate::executor::handler::app(AppAction::RunPrintJsonExport)),
            PrintButton::Cancel => {
                let view = self
                    .context
                    .as_ref()
                    .map(|context| crate::buffer::AppView::Form(context.path.clone()))
                    .unwrap_or(crate::buffer::AppView::NonAdmin);
                Ok(crate::executor::handler::app(AppAction::ReplaceCurrentBuffer(view)))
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
    ) -> anyhow::Result<PageOutcome> {
        Ok(PageOutcome::continue_routing())
    }

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::PrintPreview(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            PrintPreviewButton::Edit if !self.is_archive_index() => {
                self.editing = true;
                Ok(crate::executor::handler::focus(
                    crate::focus_manager::register_page(self.focus_targets()),
                ))
            }
            PrintPreviewButton::Save => Ok(crate::executor::handler::app(AppAction::SavePrintPreview)),
            PrintPreviewButton::Edit => Ok(PageOutcome::none()),
            PrintPreviewButton::Close => Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer)),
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

include!("state/templates.rs");
#[cfg(test)]
include!("relationship_tests.rs");
