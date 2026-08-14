// src/utils/data_converter.rs

use common::decimal::{is_decimal_data_type, parse_decimal_exact};
use common::proto::komp_ac::table_structure::TableStructureResponse;
use prost_types::{NullValue, Value, value::Kind};
use std::collections::HashMap;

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
                    "BOOL" => match str_value.to_lowercase().parse::<bool>() {
                        Ok(v) => Kind::BoolValue(v),
                        Err(_) => {
                            return Err(format!(
                                "Invalid boolean for '{}': must be 'true' or 'false'",
                                key
                            ));
                        }
                    },
                    "INT8" | "INT4" | "INT2" | "SERIAL" | "BIGSERIAL" => {
                        match str_value.parse::<f64>() {
                            Ok(v) => Kind::NumberValue(v),
                            Err(_) => {
                                return Err(format!(
                                    "Invalid number for '{}': must be a whole number",
                                    key
                                ));
                            }
                        }
                    }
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
        assert_eq!(convert("INT8", "42").unwrap(), Kind::NumberValue(42.0));
        assert_eq!(
            convert("TEXT", "12.50").unwrap(),
            Kind::StringValue("12.50".to_string())
        );
    }
}
