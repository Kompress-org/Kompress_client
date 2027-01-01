use super::model::{Description, Preview};
use common::domain::Reviewed;
use common::proto::kompress::posting_templates::{
    PostingTemplateInputKind, PreviewPostingTemplateRequest,
};
use kompress_app::transport::PostOperation;
use std::collections::HashMap;
use tui_pages::canvas::{DataProvider, FormEditor};

pub type Key = (String, i64);

/// The values the server previewed, with the token of the rows it showed.
pub type ReviewedPosting = Reviewed<PreviewPostingTemplateRequest>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKey {
    Document,
    Date,
    Input(usize),
}

#[derive(Debug, Clone)]
pub struct Field {
    pub key: FieldKey,
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Default)]
pub struct Form {
    pub fields: Vec<Field>,
}
impl DataProvider for Form {
    fn field_count(&self) -> usize {
        self.fields.len()
    }
    fn field_name(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map_or("", |field| field.label.as_str())
    }
    fn field_value(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map_or("", |field| field.value.as_str())
    }
    fn set_field_value(&mut self, index: usize, value: String) {
        if let Some(field) = self.fields.get_mut(index) {
            field.value = value;
        }
    }
}

pub struct PageState {
    pub description: Description,
    pub editor: FormEditor<Form>,
    pub baseline: Vec<String>,
    pub preview: Option<(ReviewedPosting, Preview)>,
    /// The server posted nothing for this preview and wants another one.
    pub refused: bool,
    /// One operation for the same values, whatever happened to its answer and
    /// however often they were previewed, so they are never posted twice.
    pub pending: Option<(PreviewPostingTemplateRequest, PostOperation)>,
    pub default_date: String,
}

impl PageState {
    pub fn new(description: Description, timezone: Option<&str>) -> Self {
        let today = timezone
            .and_then(|zone| jiff::tz::TimeZone::get(zone).ok())
            .map_or_else(jiff::ZonedDateTime::now, |zone| {
                jiff::ZonedDateTime::now().with_time_zone(zone)
            })
            .date()
            .to_string();
        let mut page = Self {
            description,
            editor: FormEditor::new(Form::default()),
            baseline: vec![],
            preview: None,
            refused: false,
            pending: None,
            default_date: today,
        };
        page.reset(false);
        page
    }
    pub fn reset(&mut self, keep_date: bool) {
        let date = if keep_date {
            self.editor.data_provider().fields[1].value.clone()
        } else {
            self.default_date.clone()
        };
        let mut fields = vec![
            Field {
                key: FieldKey::Document,
                label: format!("{} *", crate::tr!("posting-template-document")),
                value: String::new(),
            },
            Field {
                key: FieldKey::Date,
                label: format!("{} *", crate::tr!("posting-template-date")),
                value: date,
            },
        ];
        fields.extend(
            self.description
                .inputs
                .iter()
                .enumerate()
                .map(|(index, input)| Field {
                    key: FieldKey::Input(index),
                    label: format!(
                        "{}{}{}",
                        input.label,
                        if input.kind == PostingTemplateInputKind::Money {
                            format!(" ({})", self.description.raw.currency)
                        } else {
                            String::new()
                        },
                        if input.required { " *" } else { "" }
                    ),
                    value: String::new(),
                }),
        );
        let form = Form { fields };
        self.baseline = form.capture_content();
        self.editor = FormEditor::new(form);
        self.preview = None;
        self.refused = false;
        self.pending = None;
    }
    pub fn dirty(&self) -> bool {
        self.editor.data_provider().capture_content() != self.baseline
    }
    pub fn request(&self, key: &Key) -> PreviewPostingTemplateRequest {
        let fields = &self.editor.data_provider().fields;
        PreviewPostingTemplateRequest {
            profile_name: key.0.clone(),
            template_id: key.1,
            document: fields[0].value.trim().into(),
            date: fields[1].value.trim().into(),
            inputs: self
                .description
                .inputs
                .iter()
                .enumerate()
                .filter_map(|(index, input)| {
                    let value = fields[index + 2].value.trim();
                    (!value.is_empty()).then(|| (input.key.clone(), value.into()))
                })
                .collect(),
        }
    }
    pub fn show(&mut self, reviewed: ReviewedPosting, preview: Preview) {
        self.preview = Some((reviewed, preview));
        self.refused = false;
    }
    /// What the person can confirm for these values: the preview on screen, and
    /// nothing once the values changed or the server refused it.
    pub fn reviewed(&self, request: &PreviewPostingTemplateRequest) -> Option<&ReviewedPosting> {
        self.preview
            .as_ref()
            .map(|(reviewed, _)| reviewed)
            .filter(|reviewed| !self.refused && reviewed.subject == *request)
    }
    pub fn fresh(&self, request: &PreviewPostingTemplateRequest) -> bool {
        self.reviewed(request).is_some()
    }
    pub fn operation(&mut self, request: &PreviewPostingTemplateRequest) -> PostOperation {
        match &self.pending {
            Some((previous, operation)) if previous == request => *operation,
            _ => {
                let operation = PostOperation::new();
                self.pending = Some((request.clone(), operation));
                operation
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Save,
    Revert,
    PickField,
}

#[derive(Default)]
pub struct Runtime {
    pub lists: HashMap<String, ListState>,
    pub pages: HashMap<Key, PageState>,
    pub confirm: Option<(Key, ReviewedPosting)>,
    pub discard: Option<Key>,
}

pub const LIST_SECTION: tui_pages::SectionId = tui_pages::SectionId(0);

#[derive(Default)]
pub struct ListState {
    pub rows: Vec<(i64, String)>,
    pub table: ratatui::widgets::TableState,
    pub item: usize,
}

impl ListState {
    pub fn new(rows: Vec<(i64, String)>) -> Self {
        Self { rows, ..Default::default() }
    }

    pub fn template_id(&self, item: usize) -> Option<i64> {
        self.rows.get(item).map(|row| row.0)
    }

    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        crate::focus_manager::ClientPageSpec::new().section(LIST_SECTION, self.rows.len())
    }
}

pub fn selected_profile(profile: Option<&str>) -> Option<&str> {
    profile.filter(|profile| !profile.trim().is_empty())
}
