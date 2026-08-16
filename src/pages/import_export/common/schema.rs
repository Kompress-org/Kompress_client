//! Helpers for interpreting a target table's structure and converting CSV cell
//! values into protobuf values, shared by import and export.

use crate::utils::data_converter::{BOOLEAN_INPUT_VOCABULARY, parse_boolean_input};
use anyhow::{Context, Result, bail};
use common::decimal::{is_decimal_data_type, parse_decimal_exact};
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
                && !column.read_only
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
        match parse_boolean_input(raw) {
            Some(value) => Kind::BoolValue(value),
            None => bail!(
                "Invalid boolean value '{}': {}",
                raw,
                BOOLEAN_INPUT_VOCABULARY
            ),
        }
    } else if matches!(normalized.as_str(), "BIGINT" | "INT8" | "BIGSERIAL") {
        let integer = raw
            .parse::<i64>()
            .with_context(|| format!("Invalid 64-bit integer value '{}'", raw))?;
        Kind::StringValue(integer.to_string())
    } else if matches!(normalized.as_str(), "INTEGER" | "INT" | "INT4" | "SERIAL") {
        let integer = raw
            .parse::<i32>()
            .with_context(|| format!("Invalid 32-bit integer value '{}'", raw))?;
        Kind::NumberValue(f64::from(integer))
    } else if is_decimal_data_type(&normalized) {
        let decimal = parse_decimal_exact(raw)
            .map_err(|error| anyhow::anyhow!("Invalid decimal value '{}': {}", raw, error))?;
        Kind::StringValue(decimal.to_string())
    } else {
        Kind::StringValue(raw.to_string())
    };

    Ok(Value { kind: Some(kind) })
}

#[cfg(test)]
mod tests {
    use super::{csv_value_to_proto, exportable_columns, importable_columns};
    use common::proto::komp_ac::table_structure::{TableColumn, TableStructureResponse};
    use prost_types::value::Kind;

    fn column(name: &str, read_only: bool) -> TableColumn {
        TableColumn {
            column_id: 1,
            name: name.to_string(),
            read_only,
            ..TableColumn::default()
        }
    }

    #[test]
    fn phone_import_accepts_input_fields_and_export_keeps_detected_fields() {
        let schema = TableStructureResponse {
            columns: vec![
                column("work_phone", false),
                column("work_phone_ext", false),
                column("work_phone_type", true),
                column("work_phone_country", true),
                column("work_phone_calling_code", true),
            ],
        };

        let importable = importable_columns(&schema);
        assert!(importable.contains("work_phone"));
        assert!(importable.contains("work_phone_ext"));
        assert!(!importable.contains("work_phone_type"));
        assert!(!importable.contains("work_phone_country"));
        assert!(!importable.contains("work_phone_calling_code"));

        let exportable = exportable_columns(&schema);
        assert!(exportable.contains(&"work_phone".to_string()));
        assert!(exportable.contains(&"work_phone_ext".to_string()));
        assert!(exportable.contains(&"work_phone_type".to_string()));
        assert!(exportable.contains(&"work_phone_country".to_string()));
        assert!(exportable.contains(&"work_phone_calling_code".to_string()));
    }

    #[test]
    fn csv_bigints_never_pass_through_f64() {
        assert_eq!(
            csv_value_to_proto("9223372036854775807", "BIGINT")
                .unwrap()
                .kind,
            Some(Kind::StringValue("9223372036854775807".to_string()))
        );
        assert!(csv_value_to_proto("9223372036854775808", "BIGINT").is_err());
    }

    #[test]
    fn csv_integers_enforce_their_sql_width() {
        assert_eq!(
            csv_value_to_proto("2147483647", "INTEGER")
                .unwrap()
                .kind,
            Some(Kind::NumberValue(2147483647.0))
        );
        assert!(csv_value_to_proto("2147483648", "INTEGER").is_err());
    }

    #[test]
    fn csv_booleans_accept_the_one_shared_vocabulary() {
        for raw in ["true", "TRUE", "t", "yes", "Y", "1"] {
            assert_eq!(
                csv_value_to_proto(raw, "BOOL").unwrap().kind,
                Some(Kind::BoolValue(true)),
                "unexpectedly rejected {raw}"
            );
        }
        for raw in ["false", "f", "no", "N", "0"] {
            assert_eq!(
                csv_value_to_proto(raw, "BOOL").unwrap().kind,
                Some(Kind::BoolValue(false)),
                "unexpectedly rejected {raw}"
            );
        }
        assert!(csv_value_to_proto("maybe", "BOOL").is_err());
    }

    #[test]
    fn csv_decimals_use_the_shared_exact_parser() {
        assert_eq!(
            csv_value_to_proto("123456789012345678901.250", "NUMERIC(30,3)")
                .unwrap()
                .kind,
            Some(Kind::StringValue(
                "123456789012345678901.250".to_string()
            ))
        );
        for value in ["1e3", "+1", " 1", "NaN"] {
            assert!(csv_value_to_proto(value, "NUMERIC").is_err());
        }
    }
}
