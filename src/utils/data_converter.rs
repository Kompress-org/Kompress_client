// src/utils/data_converter.rs

use common::decimal::{is_decimal_data_type, parse_decimal_exact};
use common::proto::komp_ac::table_structure::TableStructureResponse;
use prost_types::{NullValue, Value, value::Kind};
use std::collections::HashMap;

/// The boolean spellings every client entry point accepts, named so an error
/// message and the parser cannot drift apart.
pub const BOOLEAN_INPUT_VOCABULARY: &str =
    "must be one of true/t/yes/y/1 or false/f/no/n/0, in any case";

/// Parses a boolean the same way for typed input and for imported CSV.
///
/// The vocabulary is deliberately permissive: every accepted spelling is
/// normalised to a protobuf `BoolValue` before transport, so the server never
/// sees the difference and the two entry points cannot disagree about which
/// cell is true.
pub fn parse_boolean_input(raw: &str) -> Option<bool> {
    match raw.to_ascii_lowercase().as_str() {
        "true" | "t" | "yes" | "y" | "1" => Some(true),
        "false" | "f" | "no" | "n" | "0" => Some(false),
        _ => None,
    }
}

pub fn convert_and_validate_data(
    data: &HashMap<String, String>,
    schema: &TableStructureResponse,
) -> Result<HashMap<String, Value>, String> {
    let type_map: HashMap<_, _> = schema
        .columns
        .iter()
        .map(|col| (col.name.as_str(), col.data_type.as_str()))
        .collect();

    data.iter()
        .map(|(key, str_value)| {
            let expected_type = type_map.get(key.as_str()).unwrap_or(&"TEXT");

            let kind = if str_value.is_empty() {
                // TODO: Use the correct enum variant
                Kind::NullValue(NullValue::NullValue.into())
            } else {
                // Attempt to parse the string based on the expected type
                match *expected_type {
                    "BOOL" | "BOOLEAN" => match parse_boolean_input(str_value) {
                        Some(value) => Kind::BoolValue(value),
                        None => {
                            return Err(format!(
                                "Invalid boolean for '{}': {}",
                                key, BOOLEAN_INPUT_VOCABULARY
                            ));
                        }
                    },
                    // BIGINT cannot travel through protobuf NumberValue without
                    // losing precision above 2^53. The server accepts an exact
                    // integer string for the full i64 range.
                    "INT8" | "BIGINT" | "BIGSERIAL" => match str_value.parse::<i64>() {
                        Ok(value) => Kind::StringValue(value.to_string()),
                        Err(_) => {
                            return Err(format!(
                                "Invalid big integer for '{}': value must fit in 64 bits",
                                key
                            ));
                        }
                    },
                    // Every i32 value is exactly representable by f64, which is
                    // the only numeric protobuf Value representation. SMALLINT
                    // is deliberately absent: no user-defined column can
                    // declare it, so there is nothing to convert.
                    "INT" | "INT4" | "INTEGER" | "SERIAL" => match str_value.parse::<i32>() {
                        Ok(value) => Kind::NumberValue(f64::from(value)),
                        Err(_) => {
                            return Err(format!(
                                "Invalid integer for '{}': value must fit in 32 bits",
                                key
                            ));
                        }
                    },
                    // NUMERIC, NUMERIC(p) and NUMERIC(p,s) — the spellings behind
                    // `numeric`, `money` and `decimal(p,s)`. The server accepts
                    // nothing but a string here and parses it with the same
                    // function, so no decimal ever passes through f64.
                    decimal_type if is_decimal_data_type(decimal_type) => {
                        match parse_decimal_exact(str_value) {
                            Ok(decimal) => Kind::StringValue(decimal.to_string()),
                            Err(error) => {
                                return Err(format!("Invalid decimal for '{}': {}", key, error));
                            }
                        }
                    }
                    "TIMESTAMPTZ" | "DATE" | "TIME" | "TEXT" | "VARCHAR" | "UUID" => {
                        Kind::StringValue(str_value.clone())
                    }
                    _ => Kind::StringValue(str_value.clone()),
                }
            };
            Ok((key.clone(), Value { kind: Some(kind) }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::komp_ac::table_structure::TableColumn;

    fn schema(data_type: &str) -> TableStructureResponse {
        TableStructureResponse {
            columns: vec![TableColumn {
                column_id: 1,
                name: "amount".to_string(),
                data_type: data_type.to_string(),
                is_nullable: true,
                is_primary_key: false,
                quantity_ledger: false,
                generated: false,
                read_only: false,
                generated_from: String::new(),
                renameable: true,
            }],
        }
    }

    fn convert(data_type: &str, value: &str) -> Result<Kind, String> {
        let data = HashMap::from([("amount".to_string(), value.to_string())]);
        convert_and_validate_data(&data, &schema(data_type)).map(|converted| {
            converted
                .get("amount")
                .and_then(|value| value.kind.clone())
                .expect("converted value should carry a kind")
        })
    }

    #[test]
    fn every_decimal_spelling_is_sent_as_a_string() {
        // `numeric` and `money` are unconstrained NUMERIC; `decimal(p,s)`
        // carries its precision and scale.
        for data_type in ["NUMERIC", "NUMERIC(12)", "NUMERIC(12,3)"] {
            assert_eq!(
                convert(data_type, "12.50").unwrap(),
                Kind::StringValue("12.50".to_string()),
                "{data_type} did not convert to a string"
            );
        }
    }

    #[test]
    fn decimal_conversion_preserves_scale_and_precision() {
        for value in [
            "0",
            "-0.01",
            "12.500",
            // Beyond f64's exact integer range: this is the value that used to
            // be silently corrupted.
            "123456789012345678901.25",
        ] {
            assert_eq!(
                convert("NUMERIC(30,10)", value).unwrap(),
                Kind::StringValue(value.to_string()),
                "{value} did not round trip"
            );
        }
    }

    #[test]
    fn decimal_conversion_rejects_what_the_server_would_reject() {
        for value in ["1e3", "+1", "1,00", " 1", "NaN", "inf", "abc"] {
            let error = convert("NUMERIC", value)
                .expect_err(&format!("unexpectedly accepted {value:?}"));
            assert!(
                error.starts_with("Invalid decimal for 'amount'"),
                "unexpected message for {value:?}: {error}"
            );
        }
    }

    #[test]
    fn empty_decimal_is_null_rather_than_a_parse_error() {
        assert_eq!(
            convert("NUMERIC(12,3)", "").unwrap(),
            Kind::NullValue(NullValue::NullValue.into())
        );
    }

    #[test]
    fn non_decimal_columns_keep_their_conversions() {
        assert_eq!(convert("BOOL", "true").unwrap(), Kind::BoolValue(true));
        assert_eq!(
            convert("INT8", "9223372036854775807").unwrap(),
            Kind::StringValue("9223372036854775807".to_string())
        );
        assert_eq!(convert("INT4", "2147483647").unwrap(), Kind::NumberValue(2147483647.0));
        assert_eq!(
            convert("TEXT", "12.50").unwrap(),
            Kind::StringValue("12.50".to_string())
        );
    }

    #[test]
    fn integer_conversion_enforces_each_sql_width_without_f64_loss() {
        assert_eq!(
            convert("INT8", "-9223372036854775808").unwrap(),
            Kind::StringValue("-9223372036854775808".to_string())
        );
        assert!(convert("INT8", "9223372036854775808").is_err());
        assert!(convert("INT8", "1.5").is_err());

        assert_eq!(
            convert("INT4", "-2147483648").unwrap(),
            Kind::NumberValue(-2147483648.0)
        );
        assert!(convert("INT4", "2147483648").is_err());
    }

    #[test]
    fn booleans_accept_the_one_shared_vocabulary() {
        for raw in ["true", "TRUE", "t", "yes", "Y", "1"] {
            assert_eq!(
                convert("BOOL", raw).unwrap(),
                Kind::BoolValue(true),
                "unexpectedly rejected {raw}"
            );
        }
        for raw in ["false", "FALSE", "f", "no", "N", "0"] {
            assert_eq!(
                convert("BOOL", raw).unwrap(),
                Kind::BoolValue(false),
                "unexpectedly rejected {raw}"
            );
        }
        for raw in ["maybe", "2", "yeah", " true"] {
            assert!(convert("BOOL", raw).is_err(), "unexpectedly accepted {raw}");
        }
    }
}
