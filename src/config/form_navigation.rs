use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use toml_edit::{DocumentMut, Item, Table, value};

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
    pub strategy: FormCursorStrategy,
    #[serde(default)]
    pub placement: FormCursorPlacement,
    #[serde(default)]
    pub column: Option<String>,
}

impl Default for FormCursorPolicy {
    fn default() -> Self {
        Self {
            strategy: FormCursorStrategy::PreserveField,
            placement: FormCursorPlacement::PreserveColumn,
            column: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FormCursorStrategy {
    #[default]
    PreserveField,
    FirstEditable,
    FirstEmptyEditable,
    Field,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FormCursorPlacement {
    Start,
    End,
    #[default]
    PreserveColumn,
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

    pub fn set_cursor_for_table(&mut self, path: &str, policy: FormCursorPolicy) {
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

impl FormCursorStrategy {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PreserveField => "preserve_field",
            Self::FirstEditable => "first_editable",
            Self::FirstEmptyEditable => "first_empty_editable",
            Self::Field => "field",
        }
    }
}

impl FormCursorPlacement {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
            Self::PreserveColumn => "preserve_column",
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

    cursor["strategy"] = value(policy.strategy.as_str());
    cursor["placement"] = value(policy.placement.as_str());
    if let Some(column) = &policy.column {
        cursor["column"] = value(column);
    } else {
        cursor.remove("column");
    }
    Ok(())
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
    match policy.strategy {
        FormCursorStrategy::Field => {
            if policy.column.as_ref().is_none_or(|column| column.trim().is_empty()) {
                bail!("{name}.column is required when strategy is 'field'");
            }
        }
        _ if policy.column.is_some() => {
            bail!("{name}.column is only valid when strategy is 'field'");
        }
        _ => {}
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
                strategy = "preserve_field"
                placement = "preserve_column"

                [tables."sales/invoices".cursor]
                strategy = "field"
                column = "document_number"
                placement = "end"
            "#,
        )
        .unwrap();
        config.validate().unwrap();

        assert_eq!(
            config.cursor_for_table("sales/invoices").strategy,
            FormCursorStrategy::Field
        );
        assert_eq!(
            config.cursor_for_table("sales/customers").strategy,
            FormCursorStrategy::PreserveField
        );
    }

    #[test]
    fn field_strategy_requires_a_column() {
        let config: FormNavigationConfig = toml::from_str(
            r#"
                [cursor]
                strategy = "field"
                placement = "start"
            "#,
        )
        .unwrap();

        assert!(config.validate().is_err());
    }

    #[test]
    fn persistence_keeps_comments_and_writes_only_the_table_override() {
        let path = temporary_config(
            "# keep this comment\n[cursor]\nstrategy = \"preserve_field\"\nplacement = \"preserve_column\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_cursor_for_table(
            "sales/invoices",
            FormCursorPolicy {
                strategy: FormCursorStrategy::Field,
                placement: FormCursorPlacement::End,
                column: Some("document_number".to_string()),
            },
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
        let contents =
            "# untouched\n[cursor]\nstrategy = \"preserve_field\"\nplacement = \"preserve_column\"\n";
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
    fn persisting_default_removes_an_existing_override() {
        let path = temporary_config(
            "# global remains\n[cursor]\nstrategy = \"preserve_field\"\nplacement = \"preserve_column\"\n\n[tables.\"sales/invoices\".cursor]\nstrategy = \"first_editable\"\nplacement = \"start\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        let global = config.cursor.clone();
        config.set_cursor_for_table("sales/invoices", global);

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
}
