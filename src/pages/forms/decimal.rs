// src/pages/forms/decimal.rs
//!
//! Decimal fields on the forms page.
//!
//! Every `NUMERIC` column reaches the client as a string and leaves as one, so
//! a value is never routed through `f64`. Input is judged with
//! [`common::decimal::parse_decimal_exact`] — the same function the server
//! parses with — and stored values are displayed exactly as the server wrote
//! them, including trailing zeros, because rounding belongs to the server,
//! which knows the column's `MoneyRounding` policy and ISO currency exponent.

use common::decimal::{is_decimal_data_type, parse_decimal_exact};
use tui_pages::canvas::{FieldSemantic, FieldSemanticDiagnostic};

/// A `NUMERIC` column, with the precision and scale it declared.
///
/// `numeric` and `money` columns are unconstrained (`NUMERIC`), so they carry
/// no limits; `decimal(p,s)` columns arrive as `NUMERIC(p,s)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecimalField {
    precision: Option<u32>,
    scale: Option<u32>,
}

impl DecimalField {
    /// Builds the semantic for a column type reported by `GetTableStructure`.
    pub fn from_data_type(data_type: &str) -> Option<Self> {
        let data_type = data_type.trim();
        if !is_decimal_data_type(data_type) {
            return None;
        }

        let arguments = data_type
            .split_once('(')
            .and_then(|(_, rest)| rest.strip_suffix(')'));
        let Some(arguments) = arguments else {
            // Unconstrained NUMERIC: `numeric` and `money`.
            return Some(Self {
                precision: None,
                scale: None,
            });
        };

        let (precision, scale) = match arguments.split_once(',') {
            Some((precision, scale)) => (precision, Some(scale)),
            None => (arguments, None),
        };

        Some(Self {
            precision: precision.trim().parse().ok(),
            scale: scale.and_then(|scale| scale.trim().parse().ok()),
        })
    }

    /// The value to send to the server, or why it cannot be sent.
    pub fn canonical_value(&self, raw: &str) -> Result<String, String> {
        if raw.trim().is_empty() {
            return Ok(String::new());
        }
        parse_decimal_exact(raw).map(|decimal| decimal.to_string())
    }

    /// How many digits sit left of the decimal point once the value is rounded
    /// to the column's scale — the quantity `NUMERIC(p,s)` bounds by `p - s`.
    fn integer_digits(&self, raw: &str) -> usize {
        let unsigned = raw.strip_prefix('-').unwrap_or(raw);
        let integer = unsigned.split('.').next().unwrap_or_default();
        let significant = integer.trim_start_matches('0');
        significant.len()
    }

    fn fraction_digits(&self, raw: &str) -> usize {
        raw.split_once('.')
            .map_or(0, |(_, fraction)| fraction.len())
    }
}

impl FieldSemantic for DecimalField {
    fn diagnostics(&self, raw: &str) -> Vec<FieldSemanticDiagnostic> {
        if raw.trim().is_empty() {
            return Vec::new();
        }

        if let Err(error) = parse_decimal_exact(raw) {
            return vec![FieldSemanticDiagnostic::error(error)];
        }

        let mut diagnostics = Vec::new();
        if let (Some(precision), Some(scale)) = (self.precision, self.scale) {
            // Postgres rounds a value to the column scale on write and rejects
            // it only when the integer part no longer fits.
            let integer_capacity = (precision - scale) as usize;
            if self.integer_digits(raw) > integer_capacity {
                diagnostics.push(FieldSemanticDiagnostic::error(format!(
                    "Value exceeds NUMERIC({precision},{scale}): at most {integer_capacity} \
                     digits before the decimal point"
                )));
            }

            let fraction_digits = self.fraction_digits(raw);
            if fraction_digits > scale as usize {
                diagnostics.push(FieldSemanticDiagnostic::warning(format!(
                    "Stored with {scale} decimal places; {fraction_digits} entered"
                )));
            }
        }

        diagnostics
    }
}

/// Facts shown in the data menu for a decimal field.
pub fn data_facts(field: DecimalField, raw: &str) -> Vec<(String, String)> {
    let Some(precision) = field.precision else {
        return Vec::new();
    };

    let declared = match field.scale {
        Some(scale) => format!("{precision}, {scale}"),
        None => precision.to_string(),
    };
    let mut rows = vec![("Precision".to_string(), declared)];

    if let (Some(scale), Ok(decimal)) = (field.scale, parse_decimal_exact(raw)) {
        let stored = decimal.round_dp(scale);
        if stored != decimal {
            rows.push(("Stored as".to_string(), stored.to_string()));
        }
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use tui_pages::canvas::FieldSemanticDiagnosticSeverity;

    fn severities(field: DecimalField, raw: &str) -> Vec<FieldSemanticDiagnosticSeverity> {
        field
            .diagnostics(raw)
            .into_iter()
            .map(|diagnostic| diagnostic.severity)
            .collect()
    }

    #[test]
    fn every_numeric_spelling_builds_a_field() {
        assert_eq!(
            DecimalField::from_data_type("NUMERIC"),
            Some(DecimalField {
                precision: None,
                scale: None
            })
        );
        assert_eq!(
            DecimalField::from_data_type("NUMERIC(12)"),
            Some(DecimalField {
                precision: Some(12),
                scale: None
            })
        );
        assert_eq!(
            DecimalField::from_data_type("NUMERIC(12,3)"),
            Some(DecimalField {
                precision: Some(12),
                scale: Some(3)
            })
        );
        assert_eq!(DecimalField::from_data_type("TEXT"), None);
        assert_eq!(DecimalField::from_data_type("INT8"), None);
    }

    #[test]
    fn canonical_value_matches_the_server_parser() {
        let field = DecimalField::from_data_type("NUMERIC").unwrap();

        assert_eq!(field.canonical_value("12.50").unwrap(), "12.50");
        assert_eq!(
            field.canonical_value("123456789012345678901.25").unwrap(),
            "123456789012345678901.25"
        );
        assert_eq!(field.canonical_value("").unwrap(), "");
        for raw in ["1e3", "+1", "1,00", "NaN", "abc"] {
            assert!(
                field.canonical_value(raw).is_err(),
                "unexpectedly accepted {raw:?}"
            );
        }
    }

    #[test]
    fn unparseable_input_is_the_only_diagnostic() {
        let field = DecimalField::from_data_type("NUMERIC(12,3)").unwrap();

        assert_eq!(
            severities(field, "1e3"),
            vec![FieldSemanticDiagnosticSeverity::Error]
        );
        assert!(severities(field, "").is_empty());
        assert!(severities(field, "12.500").is_empty());
    }

    #[test]
    fn extra_decimal_places_warn_because_the_server_rounds_them() {
        let field = DecimalField::from_data_type("NUMERIC(12,3)").unwrap();

        assert_eq!(
            severities(field, "1.23456"),
            vec![FieldSemanticDiagnosticSeverity::Warning]
        );
        assert_eq!(
            data_facts(field, "1.23456"),
            vec![
                ("Precision".to_string(), "12, 3".to_string()),
                ("Stored as".to_string(), "1.235".to_string()),
            ]
        );
    }

    #[test]
    fn a_value_too_large_for_the_column_is_an_error() {
        let field = DecimalField::from_data_type("NUMERIC(5,2)").unwrap();

        assert!(severities(field, "999.99").is_empty());
        assert_eq!(
            severities(field, "-1234.56"),
            vec![FieldSemanticDiagnosticSeverity::Error]
        );
        // Leading zeros do not count against the column's capacity.
        assert!(severities(field, "000999.99").is_empty());
    }

    #[test]
    fn unconstrained_numeric_carries_no_limits() {
        let field = DecimalField::from_data_type("NUMERIC").unwrap();

        assert!(severities(field, "123456789012345678901.2345").is_empty());
        assert!(data_facts(field, "1.25").is_empty());
    }
}
