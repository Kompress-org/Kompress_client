//! Helpers for interpreting a target table's structure and converting CSV cell
//! values into protobuf values, shared by import and export.

use anyhow::{Context, Result, bail};
use common::proto::komp_ac::table_structure::TableStructureResponse;
use prost_types::{NullValue, Value, value::Kind};
use std::collections::{HashMap, HashSet};

/// Columns that may be written to when importing rows.
pub fn importable_columns(schema: &TableStructureResponse) -> HashSet<String> {
    schema
        .columns
        .iter()
        .filter(|column| {
            !column.is_primary_key
                && column.name != "id"
                && column.name != "created_at"
                && column.name != "row_revision"
        })
        .map(|column| column.name.clone())
        .collect()
}

/// Columns that are emitted when exporting rows.
pub fn exportable_columns(schema: &TableStructureResponse) -> Vec<String> {
    schema
        .columns
        .iter()
        .filter(|column| {
            !column.is_primary_key
                && column.name != "id"
                && column.name != "deleted"
                && column.name != "created_at"
                && column.name != "row_revision"
        })
        .map(|column| column.name.clone())
        .collect()
}

/// Maps each column name to its declared SQL data type.
pub fn column_type_map(schema: &TableStructureResponse) -> HashMap<String, String> {
    schema
        .columns
        .iter()
        .map(|column| (column.name.clone(), column.data_type.clone()))
        .collect()
}

/// Converts a raw CSV cell into a protobuf [`Value`] according to its column type.
pub fn csv_value_to_proto(raw: &str, data_type: &str) -> Result<Value> {
    if raw.is_empty() {
        return Ok(Value {
            kind: Some(Kind::NullValue(NullValue::NullValue as i32)),
        });
    }

    let normalized = data_type.to_ascii_uppercase();
    let kind = if normalized == "BOOLEAN" || normalized == "BOOL" {
        match raw.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" | "yes" | "y" => Kind::BoolValue(true),
            "false" | "f" | "0" | "no" | "n" => Kind::BoolValue(false),
            _ => bail!("Invalid boolean value '{}'", raw),
        }
    } else if matches!(
        normalized.as_str(),
        "INTEGER" | "INT" | "INT4" | "INT2" | "BIGINT" | "INT8"
    ) {
        let integer = raw
            .parse::<i64>()
            .with_context(|| format!("Invalid integer value '{}'", raw))?;
        Kind::NumberValue(integer as f64)
    } else if normalized.starts_with("NUMERIC") || normalized.starts_with("DECIMAL") {
        Kind::StringValue(raw.to_string())
    } else {
        Kind::StringValue(raw.to_string())
    };

    Ok(Value { kind: Some(kind) })
}
