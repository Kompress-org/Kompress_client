use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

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

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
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
}
