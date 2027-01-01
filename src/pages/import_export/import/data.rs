use anyhow::{Result, bail};
use common::domain::ImportContractRef;
use kompress_app::import_export::ResolvedImportTarget;
use serde::{Deserialize, Serialize};
use tui_pages::canvas::DataProvider;

#[derive(Debug, Clone, Default)]
pub struct CsvPreview {
    pub profile_header: Vec<String>,
    pub table_headers: Vec<String>,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total_preview_rows: usize,
}

/// The tables a preview of this file was made for. Importing the file later has
/// to find the same tables at the same revision, whatever their names lead to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewedImport {
    csv_path: String,
    profile_name: String,
    tables: Vec<(String, ImportContractRef)>,
}

impl ReviewedImport {
    pub fn new(csv_path: &str, target: &ResolvedImportTarget) -> Self {
        Self {
            csv_path: csv_path.trim().to_string(),
            profile_name: target.profile_name.clone(),
            tables: target.tables.iter().map(|table| (table.name.clone(), table.contract)).collect(),
        }
    }

    /// Refuses tables that are no longer the previewed ones. Another file or
    /// profile was never previewed, so there is nothing to compare it with.
    pub fn ensure_current(&self, csv_path: &str, target: &ResolvedImportTarget) -> Result<()> {
        if self.csv_path != csv_path.trim() || self.profile_name != target.profile_name {
            return Ok(());
        }
        for table in &target.tables {
            let Some((_, reviewed)) = self.tables.iter().find(|(name, _)| *name == table.name) else {
                continue;
            };
            if reviewed.table_id != table.contract.table_id {
                bail!(crate::tr!("import-contract-replaced", "table" => table.name.as_str()));
            }
            if reviewed.revision != table.contract.revision {
                bail!(crate::tr!("import-contract-changed", "table" => table.name.as_str()));
            }
        }
        Ok(())
    }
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
    pub can_export_head: bool,
    pub progress: ImportProgress,
    pub failed_csv_row: Option<usize>,
    pub preview: CsvPreview,
    /// Kept until the import succeeds, so a retry never takes over a table that
    /// changed after the preview.
    pub reviewed: Option<ReviewedImport>,
    pub status_message: String,
    pub has_unsaved_changes: bool,
}

impl ImportData {
    pub const FIELD_COUNT: usize = 1;

    pub fn new(target_profile: String, target_table: String) -> Self {
        let target_tables =
            crate::pages::import_export::export::data::parse_target_tables(&target_table);
        Self {
            source_table: target_table.clone(),
            can_export_head: !target_profile.trim().is_empty(),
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
            can_export_head: false,
            progress: ImportProgress::default(),
            failed_csv_row: None,
            preview: CsvPreview::default(),
            reviewed: None,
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
        // Locale is fixed at startup, so the localized labels are computed once
        // and stored for the program lifetime (the trait requires `&str`).
        static LABELS: std::sync::OnceLock<[String; 1]> = std::sync::OnceLock::new();
        let labels = LABELS.get_or_init(|| [crate::tr!("field-csv-path")]);
        labels.get(index).map(String::as_str).unwrap_or("")
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.csv_path,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.csv_path = value,
            _ => return,
        }
        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        false
    }
}
