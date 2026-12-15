#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintContext {
    pub path: String,
    pub profile_name: String,
    pub table_name: String,
    pub row_id: i64,
    pub position: u64,
    pub enabled_document_templates: Vec<DocumentTemplateVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintPreviewData {
    pub context: Option<PrintContext>,
    pub document_run_id: i64,
    pub schema_id: Option<i64>,
    pub version_number: i32,
    pub document_version: i32,
    pub draft_version: Option<i32>,
    pub source_records: Vec<SourceRecord>,
    pub template_name: Option<String>,
    pub template_kind: Option<String>,
    pub template_path: Option<String>,
    pub data_json: String,
    pub rendered_output: String,
    pub output_path: Option<String>,
    pub archive_entries: Vec<DocumentArchiveEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentArchiveEntry {
    pub snapshot_id: i64,
    pub document_run_id: i64,
    pub schema_id: Option<i64>,
    pub version_number: i32,
    pub document_version: i32,
    pub draft_version: Option<i32>,
    pub source_records: Vec<SourceRecord>,
    pub template_name: Option<String>,
    pub template_kind: Option<String>,
    pub template_path: Option<String>,
    pub data_json: String,
    pub change_kind: common::proto::kompress::document_data::DocumentDataChangeKind,
    pub updated_at: String,
}

impl PrintPreviewData {
    pub fn empty() -> Self {
        Self {
            context: None,
            document_run_id: 0,
            schema_id: None,
            version_number: 0,
            document_version: 0,
            draft_version: None,
            source_records: Vec::new(),
            template_name: None,
            template_kind: None,
            template_path: None,
            data_json: "{}".to_string(),
            rendered_output: String::new(),
            output_path: None,
            archive_entries: Vec::new(),
        }
    }

    pub fn document_archive(entries: Vec<DocumentArchiveEntry>) -> Self {
        Self {
            archive_entries: entries,
            ..Self::empty()
        }
    }

    pub fn is_documents_index(&self) -> bool {
        self.document_run_id == 0
            && self.context.is_none()
            && self.template_name.is_none()
            && self.rendered_output.is_empty()
    }
}
