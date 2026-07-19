use tui_pages::canvas::DataProvider;

#[derive(Debug, Clone, Default)]
pub struct ExportPreview {
    pub table_headers: Vec<String>,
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
    pub target_tables: Vec<String>,
    pub preview: ExportPreview,
    pub status_message: String,
    pub has_unsaved_changes: bool,
}

impl ExportData {
    pub const FIELD_COUNT: usize = 4;

    pub fn new(target_profile: String, target_table: String) -> Self {
        let target_tables = parse_target_tables(&target_table);
        Self {
            target_profile,
            target_table,
            target_tables,
            ..Default::default()
        }
    }

    pub fn default_export_path(&self) -> String {
        let table_part = if self.target_tables.len() > 1 {
            self.target_tables.join("_")
        } else {
            self.target_table.clone()
        };
        crate::config::storage::sanitise_generated_filename(&format!(
            "{}_{}_export.csv",
            self.target_profile, table_part
        ))
    }

    pub fn export_filename(&self) -> String {
        if self.filename.trim().is_empty() {
            self.default_export_path()
        } else {
            self.filename.clone()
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
            target_tables: Vec::new(),
            preview: ExportPreview::default(),
            status_message: crate::tr!("status-export-hint"),
            has_unsaved_changes: false,
        }
    }
}

impl DataProvider for ExportData {
    fn field_count(&self) -> usize {
        Self::FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        // Locale is fixed at startup, so the localized labels are computed once
        // and stored for the program lifetime (the trait requires `&str`).
        static LABELS: std::sync::OnceLock<[String; 4]> = std::sync::OnceLock::new();
        let labels = LABELS.get_or_init(|| {
            [
                crate::tr!("field-export-path"),
                crate::tr!("field-filename"),
                crate::tr!("field-target-profile"),
                crate::tr!("field-target-table"),
            ]
        });
        labels.get(index).map(String::as_str).unwrap_or("")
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
            3 => {
                self.target_table = value;
                self.target_tables = parse_target_tables(&self.target_table);
            }
            _ => return,
        }
        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        false
    }
}

pub fn parse_target_tables(target_table: &str) -> Vec<String> {
    target_table
        .split(',')
        .map(str::trim)
        .filter(|table| !table.is_empty())
        .map(ToString::to_string)
        .collect()
}
