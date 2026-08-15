use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use toml_edit::{DocumentMut, InlineTable, Item, Table, Value, value};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FormNavigationConfig {
    #[serde(default)]
    pub cursor: FormCursorPolicy,
    #[serde(default)]
    pub tables: HashMap<String, TableNavigationConfig>,
}

impl Default for FormNavigationConfig {
    fn default() -> Self {
        Self {
            cursor: FormCursorPolicy::default(),
            tables: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TableNavigationConfig {
    #[serde(default)]
    pub cursor: Option<FormCursorPolicy>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FormCursorPolicy {
    #[serde(default)]
    pub row: FormCursorRowPlacement,
    #[serde(default)]
    pub column: FormCursorColumnPlacement,
}

impl Default for FormCursorPolicy {
    fn default() -> Self {
        Self {
            row: FormCursorRowPlacement::default(),
            column: FormCursorColumnPlacement::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FormCursorRowKeyword {
    Preserve,
    #[default]
    FirstEditable,
    FirstEmpty,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum FormCursorRowPlacement {
    Keyword(FormCursorRowKeyword),
    Field { field: String },
}

impl Default for FormCursorRowPlacement {
    fn default() -> Self {
        Self::Keyword(FormCursorRowKeyword::FirstEditable)
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FormCursorColumnKeyword {
    Preserve,
    #[default]
    Start,
    End,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum FormCursorColumnPlacement {
    Keyword(FormCursorColumnKeyword),
    Column(usize),
}

impl Default for FormCursorColumnPlacement {
    fn default() -> Self {
        Self::Keyword(FormCursorColumnKeyword::Start)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistTableCursorResult {
    UnchangedDefault,
    UnchangedOverride,
    RemovedOverride,
    SavedOverride,
}

impl FormNavigationConfig {
    pub fn load_from_path(path: &Path) -> Result<Self> {
        let contents = std::fs::read_to_string(path).with_context(|| {
            format!(
                "Failed to read form navigation configuration at '{}'",
                path.display()
            )
        })?;
        let config = toml::from_str::<Self>(&contents).with_context(|| {
            format!(
                "Failed to parse form navigation configuration at '{}'",
                path.display()
            )
        })?;
        config.validate()?;
        Ok(config)
    }

    pub fn cursor_for_table(&self, path: &str) -> &FormCursorPolicy {
        self.tables
            .get(path)
            .and_then(|table| table.cursor.as_ref())
            .unwrap_or(&self.cursor)
    }

    pub fn set_row_for_table(&mut self, path: &str, row: FormCursorRowPlacement) {
        let mut policy = self.cursor_for_table(path).clone();
        policy.row = row;
        self.set_cursor_for_table(path, policy);
    }

    pub fn set_column_for_table(&mut self, path: &str, column: FormCursorColumnPlacement) {
        let mut policy = self.cursor_for_table(path).clone();
        policy.column = column;
        self.set_cursor_for_table(path, policy);
    }

    pub fn persist_table_cursor(
        &self,
        config_path: &Path,
        table_path: &str,
    ) -> Result<PersistTableCursorResult> {
        let contents = std::fs::read_to_string(config_path).with_context(|| {
            format!(
                "Failed to read form navigation configuration at '{}'",
                config_path.display()
            )
        })?;
        let disk_config = toml::from_str::<Self>(&contents).with_context(|| {
            format!(
                "Failed to parse form navigation configuration at '{}'",
                config_path.display()
            )
        })?;
        disk_config.validate()?;

        let policy = self.cursor_for_table(table_path);
        let disk_policy = disk_config
            .tables
            .get(table_path)
            .and_then(|table| table.cursor.as_ref());
        let is_default = policy == &disk_config.cursor;
        if is_default && disk_policy.is_none() {
            return Ok(PersistTableCursorResult::UnchangedDefault);
        }
        if !is_default && disk_policy == Some(policy) {
            return Ok(PersistTableCursorResult::UnchangedOverride);
        }

        let mut document = contents.parse::<DocumentMut>().with_context(|| {
            format!(
                "Failed to edit form navigation configuration at '{}'",
                config_path.display()
            )
        })?;
        let result = if is_default {
            remove_table_cursor(&mut document, table_path);
            PersistTableCursorResult::RemovedOverride
        } else {
            write_table_cursor(&mut document, table_path, policy)?;
            PersistTableCursorResult::SavedOverride
        };

        let updated = document.to_string();
        let updated_config = toml::from_str::<Self>(&updated)
            .context("Generated form navigation configuration is invalid")?;
        updated_config.validate()?;
        std::fs::write(config_path, updated).with_context(|| {
            format!(
                "Failed to write form navigation configuration at '{}'",
                config_path.display()
            )
        })?;
        Ok(result)
    }

    fn set_cursor_for_table(&mut self, path: &str, policy: FormCursorPolicy) {
        if policy == self.cursor {
            if let Some(table) = self.tables.get_mut(path) {
                table.cursor = None;
                if table == &TableNavigationConfig::default() {
                    self.tables.remove(path);
                }
            }
            return;
        }
        self.tables.insert(
            path.to_string(),
            TableNavigationConfig {
                cursor: Some(policy),
            },
        );
    }

    fn validate(&self) -> Result<()> {
        validate_policy("cursor", &self.cursor)?;
        for (path, table) in &self.tables {
            let components = path.split('/').collect::<Vec<_>>();
            if components.len() != 2 || components.iter().any(|part| part.trim().is_empty()) {
                bail!("form navigation table key '{path}' must use the 'profile/table' form");
            }
            if let Some(cursor) = &table.cursor {
                validate_policy(&format!("tables.{path}.cursor"), cursor)?;
            }
        }
        Ok(())
    }
}

impl FormCursorRowPlacement {
    pub fn description(&self) -> String {
        match self {
            Self::Keyword(FormCursorRowKeyword::Preserve) => "preserve".to_string(),
            Self::Keyword(FormCursorRowKeyword::FirstEditable) => "first-editable".to_string(),
            Self::Keyword(FormCursorRowKeyword::FirstEmpty) => "first-empty".to_string(),
            Self::Field { field } => format!("field {field}"),
        }
    }
}

impl FormCursorColumnPlacement {
    pub fn description(&self) -> String {
        match self {
            Self::Keyword(FormCursorColumnKeyword::Preserve) => "preserve".to_string(),
            Self::Keyword(FormCursorColumnKeyword::Start) => "start".to_string(),
            Self::Keyword(FormCursorColumnKeyword::End) => "end".to_string(),
            Self::Column(column) => column.to_string(),
        }
    }
}

fn implicit_table() -> Table {
    let mut table = Table::new();
    table.set_implicit(true);
    table
}

fn write_table_cursor(
    document: &mut DocumentMut,
    table_path: &str,
    policy: &FormCursorPolicy,
) -> Result<()> {
    let tables = document
        .entry("tables")
        .or_insert_with(|| Item::Table(implicit_table()))
        .as_table_mut()
        .context("form navigation 'tables' value must be a TOML table")?;
    let table = tables
        .entry(table_path)
        .or_insert_with(|| Item::Table(implicit_table()))
        .as_table_mut()
        .with_context(|| format!("form navigation table '{table_path}' must be a TOML table"))?;
    let cursor = table
        .entry("cursor")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()
        .with_context(|| format!("form navigation cursor for '{table_path}' must be a TOML table"))?;

    cursor["row"] = row_item(&policy.row);
    cursor["column"] = column_item(&policy.column)?;
    Ok(())
}

fn row_item(row: &FormCursorRowPlacement) -> Item {
    match row {
        FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Preserve) => value("preserve"),
        FormCursorRowPlacement::Keyword(FormCursorRowKeyword::FirstEditable) => {
            value("first_editable")
        }
        FormCursorRowPlacement::Keyword(FormCursorRowKeyword::FirstEmpty) => value("first_empty"),
        FormCursorRowPlacement::Field { field } => {
            let mut table = InlineTable::new();
            table.insert("field", Value::from(field.as_str()));
            Item::Value(Value::InlineTable(table))
        }
    }
}

fn column_item(column: &FormCursorColumnPlacement) -> Result<Item> {
    match column {
        FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Preserve) => {
            Ok(value("preserve"))
        }
        FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start) => Ok(value("start")),
        FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End) => Ok(value("end")),
        FormCursorColumnPlacement::Column(column) => Ok(value(i64::try_from(*column).context(
            "Configured cursor column is too large to store in TOML",
        )?)),
    }
}

fn remove_table_cursor(document: &mut DocumentMut, table_path: &str) {
    let Some(tables) = document.get_mut("tables").and_then(Item::as_table_mut) else {
        return;
    };
    let remove_table = tables
        .get_mut(table_path)
        .and_then(Item::as_table_mut)
        .is_some_and(|table| {
            table.remove("cursor");
            table.is_empty()
        });
    if remove_table {
        tables.remove(table_path);
    }
    if tables.is_empty() {
        document.remove("tables");
    }
}

fn validate_policy(name: &str, policy: &FormCursorPolicy) -> Result<()> {
    if let FormCursorRowPlacement::Field { field } = &policy.row
        && field.trim().is_empty()
    {
        bail!("{name}.row field must not be empty");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_config(contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "komp_ac_form_navigation_{}_{}.toml",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn table_cursor_overrides_global_cursor() {
        let config: FormNavigationConfig = toml::from_str(
            r#"
                [cursor]
                row = "preserve"
                column = "preserve"

                [tables."sales/invoices".cursor]
                row = { field = "document_number" }
                column = "end"
            "#,
        )
        .unwrap();
        config.validate().unwrap();

        assert_eq!(
            config.cursor_for_table("sales/invoices").row,
            FormCursorRowPlacement::Field {
                field: "document_number".to_string()
            }
        );
        assert_eq!(
            config.cursor_for_table("sales/customers").row,
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Preserve)
        );
    }

    #[test]
    fn persistence_keeps_comments_and_writes_only_the_table_override() {
        let path = temporary_config(
            "# keep this comment\n[cursor]\nrow = \"preserve\"\ncolumn = \"preserve\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_row_for_table(
            "sales/invoices",
            FormCursorRowPlacement::Field {
                field: "document_number".to_string(),
            },
        );
        config.set_column_for_table(
            "sales/invoices",
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End),
        );

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableCursorResult::SavedOverride
        );
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("# keep this comment"));
        let reloaded = FormNavigationConfig::load_from_path(&path).unwrap();
        assert_eq!(
            reloaded.cursor_for_table("sales/invoices"),
            config.cursor_for_table("sales/invoices")
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn default_policy_does_not_rewrite_the_file() {
        let contents = "# untouched\n[cursor]\nrow = \"preserve\"\ncolumn = \"preserve\"\n";
        let path = temporary_config(contents);
        let config = FormNavigationConfig::load_from_path(&path).unwrap();

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableCursorResult::UnchangedDefault
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), contents);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn persisting_both_defaults_removes_an_existing_override() {
        let path = temporary_config(
            "# global remains\n[cursor]\nrow = \"preserve\"\ncolumn = \"preserve\"\n\n[tables.\"sales/invoices\".cursor]\nrow = \"first_editable\"\ncolumn = \"start\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_row_for_table(
            "sales/invoices",
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Preserve),
        );
        config.set_column_for_table(
            "sales/invoices",
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Preserve),
        );

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableCursorResult::RemovedOverride
        );
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("# global remains"));
        assert!(!saved.contains("sales/invoices"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn numeric_column_round_trips() {
        let config: FormNavigationConfig = toml::from_str(
            "[cursor]\nrow = \"first_empty\"\ncolumn = 12\n",
        )
        .unwrap();
        assert_eq!(
            config.cursor.column,
            FormCursorColumnPlacement::Column(12)
        );
    }
}
