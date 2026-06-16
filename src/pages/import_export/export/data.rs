use tui_pages::canvas::DataProvider;

#[derive(Debug, Clone, Default)]
pub struct ExportPreview {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total_rows: u64,
}

#[derive(Debug, Clone)]
pub struct ExportData {
    pub filename: String,
    pub export_directory: String,
    pub target_profile: String,
    pub target_table: String,
    pub preview: ExportPreview,
    pub status_message: String,
    pub has_unsaved_changes: bool,
}

impl ExportData {
    pub const FIELD_COUNT: usize = 4;

    pub fn new(target_profile: String, target_table: String) -> Self {
        Self {
            target_profile,
            target_table,
            ..Default::default()
        }
    }

    pub fn default_export_path(&self) -> String {
        format!("{}_{}_export.csv", self.target_profile, self.target_table)
    }

    pub fn export_filename(&self) -> String {
        if self.filename.trim().is_empty() {
            self.default_export_path()
        } else {
            self.filename.trim().to_string()
        }
    }
}

impl Default for ExportData {
    fn default() -> Self {
        Self {
            filename: String::new(),
            export_directory: String::new(),
            target_profile: String::new(),
            target_table: String::new(),
            preview: ExportPreview::default(),
            status_message: "Set an export path and filename, then export.".to_string(),
            has_unsaved_changes: false,
        }
    }
}

impl DataProvider for ExportData {
    fn field_count(&self) -> usize {
        Self::FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            0 => "Export path",
            1 => "Filename",
            2 => "Target profile",
            3 => "Target table",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.export_directory,
            1 => &self.filename,
            2 => &self.target_profile,
            3 => &self.target_table,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.export_directory = value,
            1 => self.filename = value,
            2 => self.target_profile = value,
            3 => self.target_table = value,
            _ => return,
        }
        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        false
    }
}
