use serde::{Deserialize, Serialize};
use tui_pages::canvas::DataProvider;

/// Whether the page is operating as an Import flow or an Export flow.
/// The two modes share state but are presented as separate pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImportExportMode {
    #[default]
    Import,
    Export,
}

impl ImportExportMode {
    pub fn title(self) -> &'static str {
        match self {
            ImportExportMode::Import => " Import ",
            ImportExportMode::Export => " Export ",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ImportExportMode::Import => "Import",
            ImportExportMode::Export => "Export",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CsvPreview {
    pub headers: Vec<String>,
    pub mapped_headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total_preview_rows: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ImportProgress {
    pub source_table: String,
    pub target_profile: String,
    pub target_table: String,
    pub last_source_primary_key: String,
    pub rows_imported: usize,
    pub inserted_ids_count: usize,
    pub last_error: String,
}

#[derive(Debug, Clone)]
pub struct ImportExportState {
    pub csv_path: String,
    pub export_path: String,
    pub source_table: String,
    pub target_profile: String,
    pub target_table: String,
    pub field_mapping: String,
    pub chunk_size: String,
    pub progress: ImportProgress,
    pub preview: CsvPreview,
    pub status_message: String,
    pub has_unsaved_changes: bool,
}

impl ImportExportState {
    pub const FIELD_COUNT: usize = 7;

    pub fn new(target_profile: String, target_table: String) -> Self {
        Self {
            source_table: target_table.clone(),
            target_profile,
            target_table,
            chunk_size: "1000".to_string(),
            ..Default::default()
        }
    }

    pub fn parsed_chunk_size(&self) -> Result<usize, String> {
        let parsed = self
            .chunk_size
            .trim()
            .parse::<usize>()
            .map_err(|_| "Chunk size must be a number".to_string())?;
        if parsed == 0 || parsed > 10_000 {
            return Err("Chunk size must be between 1 and 10000".to_string());
        }
        Ok(parsed)
    }

    pub fn default_export_path(&self) -> String {
        format!("{}_{}_export.csv", self.target_profile, self.target_table)
    }
}

impl Default for ImportExportState {
    fn default() -> Self {
        Self {
            csv_path: String::new(),
            export_path: String::new(),
            source_table: String::new(),
            target_profile: String::new(),
            target_table: String::new(),
            field_mapping: String::new(),
            chunk_size: "1000".to_string(),
            progress: ImportProgress::default(),
            preview: CsvPreview::default(),
            status_message: "Select a CSV file path, preview it, then import in chunks.".to_string(),
            has_unsaved_changes: false,
        }
    }
}

impl DataProvider for ImportExportState {
    fn field_count(&self) -> usize {
        Self::FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            0 => "CSV path",
            1 => "Export path",
            2 => "Source table",
            3 => "Target profile",
            4 => "Target table",
            5 => "Chunk size",
            6 => "Field map",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.csv_path,
            1 => &self.export_path,
            2 => &self.source_table,
            3 => &self.target_profile,
            4 => &self.target_table,
            5 => &self.chunk_size,
            6 => &self.field_mapping,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.csv_path = value,
            1 => self.export_path = value,
            2 => self.source_table = value,
            3 => self.target_profile = value,
            4 => self.target_table = value,
            5 => self.chunk_size = value,
            6 => self.field_mapping = value,
            _ => return,
        }
        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        false
    }
}
