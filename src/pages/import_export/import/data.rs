use serde::{Deserialize, Serialize};
use tui_pages::canvas::DataProvider;

#[derive(Debug, Clone, Default)]
pub struct CsvPreview {
    pub table_headers: Vec<String>,
    pub headers: Vec<String>,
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
pub struct ImportData {
    pub csv_path: String,
    pub source_table: String,
    pub target_profile: String,
    pub target_table: String,
    pub target_tables: Vec<String>,
    pub progress: ImportProgress,
    pub preview: CsvPreview,
    pub status_message: String,
    pub has_unsaved_changes: bool,
}

impl ImportData {
    pub const FIELD_COUNT: usize = 4;

    pub fn new(target_profile: String, target_table: String) -> Self {
        let target_tables =
            crate::pages::import_export::export::data::parse_target_tables(&target_table);
        Self {
            source_table: target_table.clone(),
            target_profile,
            target_table,
            target_tables,
            ..Default::default()
        }
    }
}

impl Default for ImportData {
    fn default() -> Self {
        Self {
            csv_path: String::new(),
            source_table: String::new(),
            target_profile: String::new(),
            target_table: String::new(),
            target_tables: Vec::new(),
            progress: ImportProgress::default(),
            preview: CsvPreview::default(),
            status_message: "Select a CSV file path, preview it, then import in chunks."
                .to_string(),
            has_unsaved_changes: false,
        }
    }
}

impl DataProvider for ImportData {
    fn field_count(&self) -> usize {
        Self::FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            0 => "CSV path",
            1 => "Source table",
            2 => "Target profile",
            3 => "Target table",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.csv_path,
            1 => &self.source_table,
            2 => &self.target_profile,
            3 => &self.target_table,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.csv_path = value,
            1 => self.source_table = value,
            2 => self.target_profile = value,
            3 => {
                self.target_table = value;
                self.target_tables =
                    crate::pages::import_export::export::data::parse_target_tables(
                        &self.target_table,
                    );
            }
            _ => return,
        }
        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        false
    }
}
