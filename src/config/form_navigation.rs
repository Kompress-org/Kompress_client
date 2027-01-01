use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use toml_edit::{DocumentMut, InlineTable, Item, Table, Value, value};

pub use kompress_app::navigation::UnfilteredNavigationMode;

/// How a form navigates rows and where the cursor lands after a row change.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FormNavigationConfig {
    /// How unfiltered rows are numbered and navigated.
    #[serde(default)]
    pub unfiltered_navigation: UnfilteredNavigationMode,
    #[serde(default)]
    pub cursor: FormCursorPolicy,
    #[serde(default)]
    pub tables: HashMap<String, TableBehaviour>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TableBehaviour {
    /// `None` inherits [`FormNavigationConfig::unfiltered_navigation`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unfiltered_navigation: Option<UnfilteredNavigationMode>,
    /// `None` inherits [`FormNavigationConfig::cursor`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<FormCursorPolicy>,
}

/// Where the cursor lands after a form row changes: which field, and which
/// character column within it.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FormCursorPolicy {
    #[serde(default)]
    pub row: FormCursorRowPlacement,
    #[serde(default)]
    pub column: FormCursorColumnPlacement,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FormCursorRowKeyword {
    /// Stay on the field the cursor was already on.
    Preserve,
    /// The first editable field of the form.
    #[default]
    Start,
    /// The last editable field of the form.
    End,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum FormCursorRowPlacement {
    Keyword(FormCursorRowKeyword),
    /// A field by name. `start` and `end` are the first and last of these.
    Field {
        field: String,
    },
}

impl Default for FormCursorRowPlacement {
    fn default() -> Self {
        Self::Keyword(FormCursorRowKeyword::default())
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FormCursorColumnKeyword {
    /// Hold the column the cursor was already on.
    Preserve,
    /// Before the first character.
    #[default]
    Start,
    /// After the last character.
    End,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum FormCursorColumnPlacement {
    Keyword(FormCursorColumnKeyword),
    /// A zero-based character position, clamped to the value's length.
    Column(usize),
}

impl Default for FormCursorColumnPlacement {
    fn default() -> Self {
        Self::Keyword(FormCursorColumnKeyword::default())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistTableResult {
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

    /// Where the cursor lands for this table, falling back to the global policy.
    pub fn cursor_for_table(&self, path: &str) -> &FormCursorPolicy {
        self.tables
            .get(path)
            .and_then(|table| table.cursor.as_ref())
            .unwrap_or(&self.cursor)
    }

    pub fn unfiltered_navigation_for_table(&self, path: &str) -> UnfilteredNavigationMode {
        self.tables
            .get(path)
            .and_then(|table| table.unfiltered_navigation)
            .unwrap_or(self.unfiltered_navigation)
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

    /// A policy equal to the global one is stored as "inherit" rather than as a
    /// copy, so the table keeps following the global default when it changes.
    fn set_cursor_for_table(&mut self, path: &str, policy: FormCursorPolicy) {
        let cursor = (policy != self.cursor).then_some(policy);
        self.update_table(path, |table| table.cursor = cursor);
    }

    /// Write this table's cursor policy to the file.
    pub fn persist_table_cursor(
        &self,
        config_path: &Path,
        table_path: &str,
    ) -> Result<PersistTableResult> {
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

        let cursor = self.tables.get(table_path).and_then(|table| table.cursor.as_ref());
        let disk_cursor = disk_config.tables.get(table_path).and_then(|table| table.cursor.as_ref());
        if cursor == disk_cursor {
            return Ok(if cursor.is_some() {
                PersistTableResult::UnchangedOverride
            } else {
                PersistTableResult::UnchangedDefault
            });
        }

        let mut document = contents.parse::<DocumentMut>().with_context(|| {
            format!(
                "Failed to edit form navigation configuration at '{}'",
                config_path.display()
            )
        })?;
        write_table_cursor(&mut document, table_path, cursor)?;

        let updated = document.to_string();
        let updated_config = toml::from_str::<Self>(&updated)
            .context("Generated form navigation configuration is invalid")?;
        updated_config.validate()?;
        common::atomic_file::write_through_link(config_path, updated.as_bytes()).with_context(|| {
            format!(
                "Failed to write form navigation configuration at '{}'",
                config_path.display()
            )
        })?;
        Ok(if cursor.is_some() {
            PersistTableResult::SavedOverride
        } else {
            PersistTableResult::RemovedOverride
        })
    }

    /// Apply an edit to a table's override, dropping the entry once it carries
    /// nothing so an untouched table never lands in the file.
    fn update_table(&mut self, path: &str, edit: impl FnOnce(&mut TableBehaviour)) {
        let table = self.tables.entry(path.to_string()).or_default();
        edit(table);
        if table == &TableBehaviour::default() {
            self.tables.remove(path);
        }
    }

    fn validate(&self) -> Result<()> {
        validate_cursor("cursor", &self.cursor)?;
        for (path, table) in &self.tables {
            let components = path.split('/').collect::<Vec<_>>();
            if components.len() != 2 || components.iter().any(|part| part.trim().is_empty()) {
                bail!("form navigation table key '{path}' must use the 'profile/table' form");
            }
            if let Some(cursor) = &table.cursor {
                validate_cursor(&format!("tables.{path}.cursor"), cursor)?;
            }
        }
        Ok(())
    }
}

impl FormCursorRowPlacement {
    pub fn description(&self) -> String {
        match self {
            Self::Keyword(FormCursorRowKeyword::Preserve) => "preserve".to_string(),
            Self::Keyword(FormCursorRowKeyword::Start) => "start".to_string(),
            Self::Keyword(FormCursorRowKeyword::End) => "end".to_string(),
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
    policy: Option<&FormCursorPolicy>,
) -> Result<()> {
    let tables = document
        .entry("tables")
        .or_insert_with(|| Item::Table(implicit_table()))
        .as_table_mut()
        .context("form navigation 'tables' value must be a TOML table")?;
    let table = tables
        .entry(table_path)
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()
        .with_context(|| format!("form navigation table '{table_path}' must be a TOML table"))?;

    match policy {
        Some(policy) => {
            let cursor = table
                .entry("cursor")
                .or_insert_with(|| Item::Table(Table::new()))
                .as_table_mut()
                .with_context(|| {
                    format!("form navigation cursor for '{table_path}' must be a TOML table")
                })?;
            cursor["row"] = row_item(&policy.row);
            cursor["column"] = column_item(&policy.column)?;
        }
        None => {
            table.remove("cursor");
        }
    }

    // A table entry that no longer says anything does not belong in the file.
    if table.is_empty() {
        tables.remove(table_path);
    }
    if tables.is_empty() {
        document.remove("tables");
    }
    Ok(())
}

fn row_item(row: &FormCursorRowPlacement) -> Item {
    match row {
        FormCursorRowPlacement::Keyword(keyword) => value(match keyword {
            FormCursorRowKeyword::Preserve => "preserve",
            FormCursorRowKeyword::Start => "start",
            FormCursorRowKeyword::End => "end",
        }),
        FormCursorRowPlacement::Field { field } => {
            let mut table = InlineTable::new();
            table.insert("field", Value::from(field.as_str()));
            Item::Value(Value::InlineTable(table))
        }
    }
}

fn column_item(column: &FormCursorColumnPlacement) -> Result<Item> {
    Ok(match column {
        FormCursorColumnPlacement::Keyword(keyword) => value(match keyword {
            FormCursorColumnKeyword::Preserve => "preserve",
            FormCursorColumnKeyword::Start => "start",
            FormCursorColumnKeyword::End => "end",
        }),
        FormCursorColumnPlacement::Column(column) => value(
            i64::try_from(*column)
                .context("Configured cursor column is too large to store in TOML")?,
        ),
    })
}

fn validate_cursor(name: &str, policy: &FormCursorPolicy) -> Result<()> {
    if let FormCursorRowPlacement::Field { field } = &policy.row
        && field.trim().is_empty()
    {
        bail!("{name}.row field must name a form field");
    }
    Ok(())
}

#[cfg(test)]
include!("form_navigation_tests.rs");
