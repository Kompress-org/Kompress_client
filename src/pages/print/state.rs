use crate::buffer::PrintContext;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::state::app::state::AppState;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use ratatui::widgets::ListState;

const DEFAULT_TEMPLATE_DIR: &str = "/home/priec/Documents/programming/test/typst/generic";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintSection {
    Templates,
    Targets,
    Sources,
}

#[derive(Debug, Clone)]
pub struct PrintTemplate {
    pub name: String,
    pub typst_path: PathBuf,
    pub sample_json_path: Option<PathBuf>,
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
    Constant { value: String },
    Empty,
}

impl PrintSource {
    pub fn label(&self) -> String {
        match self {
            PrintSource::CurrentField { field } => format!("current.{field}"),
            PrintSource::RelatedField { row, field } => format!("{row}.{field}"),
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

#[derive(Clone, Debug)]
pub struct PrintState {
    pub context: Option<PrintContext>,
    pub templates: Vec<PrintTemplate>,
    pub selected_template_index: Option<usize>,
    pub target_entries: Vec<PrintTarget>,
    pub selected_target_index: Option<usize>,
    pub source_options: Vec<PrintSourceOption>,
    pub mappings: HashMap<String, PrintSource>,
    pub template_list_state: ListState,
    pub target_list_state: ListState,
    pub source_list_state: ListState,
    pub status: Option<String>,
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
        self.target_entries = self
            .templates
            .get(index)
            .and_then(|template| template.sample_json_path.as_ref())
            .map(|path| load_targets_from_json(path))
            .unwrap_or_else(|| {
                self.status = Some("Template has no readable sample JSON.".to_string());
                Vec::new()
            });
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

    fn target_count(&self) -> usize {
        self.target_entries.len()
    }

    fn source_count(&self) -> usize {
        self.source_options.len()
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
            .build()
    }
}

impl ActionHandler for PrintState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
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
                        }
                        Ok(PageActionResult::none())
                    }
                    _ if Self::selected_focus_item(focus, PrintSection::Targets).is_some() => {
                        if let Some(index) = Self::selected_focus_item(focus, PrintSection::Targets)
                        {
                            self.selected_target_index = Some(index);
                            self.target_list_state.select(Some(index));
                        }
                        Ok(PageActionResult::none())
                    }
                    _ if Self::selected_focus_item(focus, PrintSection::Sources).is_some() => {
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
                            }
                        }
                        Ok(PageActionResult::none())
                    }
                    _ => Ok(PageActionResult::none()),
                }
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, _index: usize) -> anyhow::Result<PageActionResult> {
        Ok(PageActionResult::none())
    }
}

impl Default for PrintState {
    fn default() -> Self {
        Self::new(None)
    }
}

fn discover_templates(dir: &Path) -> Vec<PrintTemplate> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let json_candidates = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flat_map(|entries| entries.filter_map(Result::ok))
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect::<Vec<_>>();

    let mut templates = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "typ"))
        .map(|typst_path| {
            let sample_json_path = dir
                .join("data.json")
                .exists()
                .then(|| dir.join("data.json"))
                .or_else(|| json_candidates.first().cloned());
            let name = typst_path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("template.typ")
                .to_string();
            PrintTemplate {
                name,
                typst_path,
                sample_json_path,
            }
        })
        .collect::<Vec<_>>();
    templates.sort_by(|left, right| left.name.cmp(&right.name));
    templates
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
