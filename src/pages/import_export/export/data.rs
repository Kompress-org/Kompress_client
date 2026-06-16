use tui_pages::canvas::DataProvider;

/// A preview of the rows that the export will write, shown on the Export page
/// as a spreadsheet so the user can see what data is being exported.
#[derive(Debug, Clone, Default)]
pub struct ExportPreview {
    /// Whether a load has been attempted yet (success or failure).
    pub loaded: bool,
    /// Exported column names, in export order.
    pub columns: Vec<String>,
    /// Sample rows (capped at [`ExportPreview::MAX_ROWS`]), each aligned to `columns`.
    pub rows: Vec<Vec<String>>,
    /// Total number of rows the export would write.
    pub total_rows: u64,
    /// Populated when the preview could not be loaded.
    pub error: Option<String>,
}

impl ExportPreview {
    /// Upper bound on rows fetched for the on-screen preview.
    pub const MAX_ROWS: usize = 100;
}

#[derive(Debug, Clone)]
pub struct ExportData {
    pub export_path: String,
    pub target_profile: String,
    pub target_table: String,
    pub status_message: String,
    pub has_unsaved_changes: bool,
}

impl ExportData {
    pub const FIELD_COUNT: usize = 3;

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
}

impl Default for ExportData {
    fn default() -> Self {
        Self {
            export_path: String::new(),
            target_profile: String::new(),
            target_table: String::new(),
            status_message: "Set an export path (or leave blank for the default), then export."
                .to_string(),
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
            1 => "Target profile",
            2 => "Target table",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.export_path,
            1 => &self.target_profile,
            2 => &self.target_table,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.export_path = value,
            1 => self.target_profile = value,
            2 => self.target_table = value,
            _ => return,
        }
        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        false
    }
}
