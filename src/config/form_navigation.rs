use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use toml_edit::{DocumentMut, InlineTable, Item, Table, Value, value};

/// Behaviour of a form page when a row changes: where the cursor lands, and
/// what each field is filled with on a new row.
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
    /// What each field is filled with on a new row, keyed by data key. Fields
    /// that are absent stay as a new row left them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, FieldBehaviour>,
}

/// The meaning of `current_position` and `total_count` on an unfiltered form.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UnfilteredNavigationMode {
    /// Use ordinal row positions and the exact visible-row count. Deleted rows
    /// disappear from the numbering, so values remain contiguous.
    Position,
    /// Use stable row ids and the highest visible id. Gaps remain visible.
    #[default]
    Id,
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

/// What one field is filled with when a new row appears.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum FieldBehaviour {
    /// Nothing. Spelled out so a table can opt a field out of a rule it would
    /// otherwise inherit.
    Unset,
    /// The value from the row that was left.
    Copy,
    /// The value last typed into this field, whichever row that was.
    Sticky,
    /// The value from the row that was left, with its trailing number raised by
    /// one and its width kept: `2026/0417` becomes `2026/0418`.
    #[serde(rename = "+1")]
    Increment,
    /// Today's date.
    Today,
    /// Empty, even where a new row would otherwise install a default.
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistTableResult {
    UnchangedDefault,
    UnchangedOverride,
    RemovedOverride,
    SavedOverride,
}

/// Which half of a table's entry a write touches. The other half, and every
/// other table, is left exactly as the file has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TablePart {
    Cursor,
    Fields,
}

static NO_FIELDS: BTreeMap<String, FieldBehaviour> = BTreeMap::new();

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

    /// What this table's fields are filled with on a new row.
    pub fn fields_for_table(&self, path: &str) -> &BTreeMap<String, FieldBehaviour> {
        self.tables
            .get(path)
            .map_or(&NO_FIELDS, |table| &table.fields)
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

    /// `None` drops the field's rule, leaving it to whatever a new row installs.
    pub fn set_field_for_table(
        &mut self,
        path: &str,
        data_key: &str,
        behaviour: Option<FieldBehaviour>,
    ) {
        self.update_table(path, |table| match behaviour {
            Some(behaviour) => {
                table.fields.insert(data_key.to_string(), behaviour);
            }
            None => {
                table.fields.remove(data_key);
            }
        });
    }

    /// Drop every field rule this table has.
    pub fn clear_fields_for_table(&mut self, path: &str) {
        self.update_table(path, |table| table.fields.clear());
    }

    /// Write this table's cursor policy to the file, leaving its field rules and
    /// every other table alone.
    pub fn persist_table_cursor(
        &self,
        config_path: &Path,
        table_path: &str,
    ) -> Result<PersistTableResult> {
        self.persist_table_part(config_path, table_path, TablePart::Cursor)
    }

    /// Write this table's field rules to the file, leaving its cursor policy and
    /// every other table alone.
    pub fn persist_table_fields(
        &self,
        config_path: &Path,
        table_path: &str,
    ) -> Result<PersistTableResult> {
        self.persist_table_part(config_path, table_path, TablePart::Fields)
    }

    fn persist_table_part(
        &self,
        config_path: &Path,
        table_path: &str,
        part: TablePart,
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

        let table = self.tables.get(table_path);
        let disk_table = disk_config.tables.get(table_path);
        let (is_set, matches_disk) = match part {
            TablePart::Cursor => (
                table.is_some_and(|table| table.cursor.is_some()),
                table.and_then(|table| table.cursor.as_ref())
                    == disk_table.and_then(|table| table.cursor.as_ref()),
            ),
            TablePart::Fields => (
                table.is_some_and(|table| !table.fields.is_empty()),
                table.map(|table| &table.fields) == disk_table.map(|table| &table.fields)
                    || (table.is_none_or(|table| table.fields.is_empty())
                        && disk_table.is_none_or(|table| table.fields.is_empty())),
            ),
        };
        if matches_disk {
            return Ok(if is_set {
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
        write_table_part(&mut document, table_path, table, part)?;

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
        Ok(if is_set {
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
            if table.fields.keys().any(|key| key.trim().is_empty()) {
                bail!("tables.{path}.fields must be keyed by field name");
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

impl FieldBehaviour {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unset => "unset",
            Self::Copy => "copy",
            Self::Sticky => "sticky",
            Self::Increment => "+1",
            Self::Today => "today",
            Self::Clear => "clear",
        }
    }

    /// What the rule does, phrased for the reader of a completion list. Kept in
    /// step with the comments at the top of `form_navigation.toml`, so the two
    /// places a user meets these words say the same thing.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Unset => "nothing — opt the field out of a rule",
            Self::Copy => "the value from the last saved row",
            Self::Sticky => "the value you last typed in this field, on any row",
            Self::Increment => "the copied value, trailing number raised by one",
            Self::Today => "today's date, written the way the field displays it",
            Self::Clear => "empty, even where a new row installs a default",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "unset" => Some(Self::Unset),
            "copy" => Some(Self::Copy),
            "sticky" => Some(Self::Sticky),
            "+1" => Some(Self::Increment),
            "today" => Some(Self::Today),
            "clear" => Some(Self::Clear),
            _ => None,
        }
    }

    pub const ALL: [Self; 6] = [
        Self::Unset,
        Self::Copy,
        Self::Sticky,
        Self::Increment,
        Self::Today,
        Self::Clear,
    ];
}

fn implicit_table() -> Table {
    let mut table = Table::new();
    table.set_implicit(true);
    table
}

fn write_table_part(
    document: &mut DocumentMut,
    table_path: &str,
    behaviour: Option<&TableBehaviour>,
    part: TablePart,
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

    match part {
        TablePart::Cursor => match behaviour.and_then(|behaviour| behaviour.cursor.as_ref()) {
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
        },
        TablePart::Fields => {
            let rules = behaviour.map(|behaviour| &behaviour.fields);
            match rules.filter(|rules| !rules.is_empty()) {
                Some(rules) => {
                    let fields = table
                        .entry("fields")
                        .or_insert_with(|| Item::Table(Table::new()))
                        .as_table_mut()
                        .with_context(|| {
                            format!(
                                "form navigation fields for '{table_path}' must be a TOML table"
                            )
                        })?;
                    let stale = fields
                        .iter()
                        .map(|(key, _)| key.to_string())
                        .filter(|key| !rules.contains_key(key))
                        .collect::<Vec<_>>();
                    for key in stale {
                        fields.remove(&key);
                    }
                    for (data_key, rule) in rules {
                        fields[data_key.as_str()] = value(rule.as_str());
                    }
                }
                None => {
                    table.remove("fields");
                }
            }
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
    fn the_shipped_default_file_parses() {
        let shipped = config(include_str!("../../default_form_navigation.toml"));
        assert_eq!(
            shipped.unfiltered_navigation,
            UnfilteredNavigationMode::Id
        );
        assert_eq!(
            shipped.cursor.row,
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Start)
        );
        assert_eq!(
            shipped.cursor.column,
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start)
        );
    }

    #[test]
    fn a_table_can_override_the_global_unfiltered_navigation_mode() {
        let config = config(
            r#"
                unfiltered_navigation = "position"

                [tables."sales/invoices"]
                unfiltered_navigation = "id"
            "#,
        );

        assert_eq!(
            config.unfiltered_navigation_for_table("sales/customers"),
            UnfilteredNavigationMode::Position
        );
        assert_eq!(
            config.unfiltered_navigation_for_table("sales/invoices"),
            UnfilteredNavigationMode::Id
        );
    }

    fn config(contents: &str) -> FormNavigationConfig {
        let config = toml::from_str::<FormNavigationConfig>(contents).unwrap();
        config.validate().unwrap();
        config
    }

    #[test]
    fn a_table_inherits_the_global_cursor_and_keeps_its_own_fields() {
        let config = config(
            r#"
                [cursor]
                row = "preserve"
                column = "preserve"

                [tables."sales/invoice_lines".fields]
                document_number = "copy"
                line_number = "+1"
            "#,
        );

        assert_eq!(
            config.cursor_for_table("sales/invoice_lines").row,
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Preserve)
        );
        assert_eq!(
            config.fields_for_table("sales/invoice_lines")["line_number"],
            FieldBehaviour::Increment
        );
        assert!(config.fields_for_table("sales/customers").is_empty());
    }

    #[test]
    fn a_table_cursor_overrides_the_global_one() {
        let config = config(
            r#"
                [cursor]
                row = "start"
                column = "start"

                [tables."sales/invoices".cursor]
                row = { field = "document_number" }
                column = "end"
            "#,
        );

        assert_eq!(
            config.cursor_for_table("sales/invoices").row,
            FormCursorRowPlacement::Field {
                field: "document_number".to_string()
            }
        );
        assert_eq!(
            config.cursor_for_table("sales/invoices").column,
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End)
        );
        assert_eq!(
            config.cursor_for_table("sales/customers").row,
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Start)
        );
    }

    #[test]
    fn start_is_the_default_for_both_axes() {
        let config = FormNavigationConfig::default();
        assert_eq!(
            config.cursor_for_table("p/t").row,
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Start)
        );
        assert_eq!(
            config.cursor_for_table("p/t").column,
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start)
        );
    }

    #[test]
    fn a_numeric_column_round_trips() {
        assert_eq!(
            config("[cursor]\nrow = \"end\"\ncolumn = 12\n")
                .cursor_for_table("p/t")
                .column,
            FormCursorColumnPlacement::Column(12)
        );
    }

    #[test]
    fn setting_a_table_cursor_back_to_the_global_one_stops_overriding_it() {
        let mut config = FormNavigationConfig::default();
        config.set_column_for_table(
            "sales/invoices",
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::End),
        );
        assert!(config.tables["sales/invoices"].cursor.is_some());

        config.set_column_for_table(
            "sales/invoices",
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start),
        );
        assert!(config.tables.is_empty());
    }

    #[test]
    fn every_token_round_trips_through_toml() {
        for behaviour in FieldBehaviour::ALL {
            let contents = format!(
                "[tables.\"p/t\".fields]\namount = \"{}\"\n",
                behaviour.as_str()
            );
            assert_eq!(
                config(&contents).fields_for_table("p/t")["amount"],
                behaviour
            );
            assert_eq!(FieldBehaviour::parse(behaviour.as_str()), Some(behaviour));
        }
    }

    #[test]
    fn an_unknown_token_is_rejected() {
        assert!(
            toml::from_str::<FormNavigationConfig>("[tables.\"p/t\".fields]\namount = \"carry\"\n")
                .is_err()
        );
    }

    #[test]
    fn editing_a_table_back_to_nothing_drops_its_override() {
        let mut config = FormNavigationConfig::default();
        config.set_field_for_table(
            "sales/invoices",
            "document_number",
            Some(FieldBehaviour::Copy),
        );
        assert!(config.tables.contains_key("sales/invoices"));

        config.set_field_for_table("sales/invoices", "document_number", None);
        assert!(config.tables.is_empty());
    }

    #[test]
    fn persistence_keeps_comments_and_writes_each_half_on_its_own() {
        let path = temporary_config(
            "# keep this comment\n[cursor]\nrow = \"start\"\ncolumn = \"start\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_row_for_table(
            "sales/invoices",
            FormCursorRowPlacement::Field {
                field: "quantity".to_string(),
            },
        );
        config.set_field_for_table(
            "sales/invoices",
            "document_number",
            Some(FieldBehaviour::Copy),
        );
        config.set_field_for_table(
            "sales/invoices",
            "line_number",
            Some(FieldBehaviour::Increment),
        );

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::SavedOverride
        );
        // Saving the cursor leaves the field rules where they were: unwritten.
        assert!(!std::fs::read_to_string(&path).unwrap().contains("fields"));
        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::SavedOverride
        );

        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("# keep this comment"));
        let reloaded = FormNavigationConfig::load_from_path(&path).unwrap();
        assert_eq!(
            reloaded.cursor_for_table("sales/invoices"),
            config.cursor_for_table("sales/invoices")
        );
        assert_eq!(
            reloaded.fields_for_table("sales/invoices"),
            config.fields_for_table("sales/invoices")
        );
        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::UnchangedOverride
        );
        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::UnchangedOverride
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn clearing_both_halves_removes_the_table_from_the_file() {
        let path = temporary_config(
            "# global remains\n[cursor]\nrow = \"start\"\ncolumn = \"start\"\n\n[tables.\"sales/invoices\".cursor]\nrow = \"end\"\ncolumn = \"end\"\n\n[tables.\"sales/invoices\".fields]\ndocument_number = \"copy\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_row_for_table(
            "sales/invoices",
            FormCursorRowPlacement::Keyword(FormCursorRowKeyword::Start),
        );
        config.set_column_for_table(
            "sales/invoices",
            FormCursorColumnPlacement::Keyword(FormCursorColumnKeyword::Start),
        );
        config.clear_fields_for_table("sales/invoices");

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::RemovedOverride
        );
        // The table survives its cursor being removed, because its rules remain.
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("sales/invoices")
        );
        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::RemovedOverride
        );

        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("# global remains"));
        assert!(!saved.contains("sales/invoices"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_removed_field_rule_leaves_the_file_without_it() {
        let path = temporary_config(
            "[tables.\"sales/invoices\".fields]\ndocument_number = \"copy\"\nline_number = \"+1\"\n",
        );
        let mut config = FormNavigationConfig::load_from_path(&path).unwrap();
        config.set_field_for_table("sales/invoices", "line_number", None);

        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::SavedOverride
        );
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("document_number"));
        assert!(!saved.contains("line_number"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn an_untouched_table_does_not_rewrite_the_file() {
        let contents = "# untouched\n[cursor]\nrow = \"start\"\ncolumn = \"start\"\n";
        let path = temporary_config(contents);
        let config = FormNavigationConfig::load_from_path(&path).unwrap();

        assert_eq!(
            config
                .persist_table_cursor(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::UnchangedDefault
        );
        assert_eq!(
            config
                .persist_table_fields(&path, "sales/invoices")
                .unwrap(),
            PersistTableResult::UnchangedDefault
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), contents);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_table_key_must_name_a_profile_and_a_table() {
        assert!(
            toml::from_str::<FormNavigationConfig>("[tables.invoices.fields]\namount = \"copy\"\n")
                .unwrap()
                .validate()
                .is_err()
        );
    }
}
