// src/pages/forms/decimal.rs
//!
//! Decimal fields on the forms page.
//!
//! Every `NUMERIC` column reaches the client as a string and leaves as one, so
//! a value is never routed through `f64`. Input is judged with
//! [`common::decimal::parse_decimal_exact`] — the same function the server
//! parses with — and stored values are displayed exactly as the server wrote
//! them, including trailing zeros.
//!
//! A `decimal(p,s)` column declares how many decimal places it stores, so a
//! value carrying more of them is rejected rather than sent: Postgres would
//! round it on write, and a silently altered amount is worse than a refused
//! one. Unconstrained `NUMERIC` — `numeric` and `money` — declares no scale,
//! and rounding there belongs to the server, which knows the column's
//! `MoneyRounding` policy and ISO currency exponent.

use common::decimal::{is_decimal_data_type, parse_decimal_exact};
use rust_decimal::Decimal;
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
        self.validate(raw).map(|decimal| decimal.to_string())
    }

    /// Parses `raw` and, for a `decimal(p,s)` column, holds it to the precision
    /// and scale that column declared. Unconstrained `NUMERIC` only has to
    /// parse.
    fn validate(&self, raw: &str) -> Result<Decimal, String> {
        let decimal = parse_decimal_exact(raw)?;
        let (Some(precision), Some(scale)) = (self.precision, self.scale) else {
            return Ok(decimal);
        };

        let fraction_digits = self.fraction_digits(raw);
        if fraction_digits > scale as usize {
            return Err(format!(
                "NUMERIC({precision},{scale}) stores {scale} decimal places; {fraction_digits} \
                 entered"
            ));
        }

        let integer_capacity = (precision.saturating_sub(scale)) as usize;
        if self.integer_digits(raw) > integer_capacity {
            return Err(format!(
                "Value exceeds NUMERIC({precision},{scale}): at most {integer_capacity} digits \
                 before the decimal point"
            ));
        }

        Ok(decimal)
    }

    /// How many digits sit left of the decimal point — the quantity
    /// `NUMERIC(p,s)` bounds by `p - s`. No rounding can carry into this count,
    /// because a value with more than `s` decimal places is rejected first.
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

        // Every rejection is an error: the field refuses exactly what
        // `canonical_value` refuses to send, so nothing shown as acceptable
        // fails at save time.
        match self.validate(raw) {
            Ok(_) => Vec::new(),
            Err(error) => vec![FieldSemanticDiagnostic::error(error)],
        }
    }
}

/// Facts shown in the data menu for a decimal field.
pub fn data_facts(field: DecimalField, _raw: &str) -> Vec<(String, String)> {
    let Some(precision) = field.precision else {
        return Vec::new();
    };

    let declared = match field.scale {
        Some(scale) => format!("{precision}, {scale}"),
        None => precision.to_string(),
    };

    vec![("Precision".to_string(), declared)]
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
    fn extra_decimal_places_are_refused_rather_than_rounded() {
        let field = DecimalField::from_data_type("NUMERIC(5,2)").unwrap();

        assert_eq!(
            severities(field, "999.999"),
            vec![FieldSemanticDiagnosticSeverity::Error]
        );
        assert!(field.canonical_value("999.999").is_err());
        // Trailing zeros are decimal places too: they still have to fit.
        assert!(field.canonical_value("1.200").is_err());
        assert!(field.canonical_value("1.20").is_ok());
        // Fewer places than the scale is fine — Postgres pads, it does not round.
        assert!(severities(field, "1.2").is_empty());
        assert!(severities(field, "1").is_empty());
    }

    #[test]
    fn a_value_too_large_for_the_column_is_an_error() {
        let field = DecimalField::from_data_type("NUMERIC(5,2)").unwrap();

        assert!(severities(field, "999.99").is_empty());
        assert_eq!(
            severities(field, "-1234.56"),
            vec![FieldSemanticDiagnosticSeverity::Error]
        );
        assert!(field.canonical_value("-1234.56").is_err());
        // Leading zeros do not count against the column's capacity.
        assert!(severities(field, "000999.99").is_empty());
    }

    #[test]
    fn the_data_menu_reports_the_declared_precision() {
        let field = DecimalField::from_data_type("NUMERIC(12,3)").unwrap();

        assert_eq!(
            data_facts(field, "1.234"),
            vec![("Precision".to_string(), "12, 3".to_string())]
        );
    }

    #[test]
    fn unconstrained_numeric_carries_no_limits() {
        let field = DecimalField::from_data_type("NUMERIC").unwrap();

        assert!(severities(field, "123456789012345678901.2345").is_empty());
        assert!(data_facts(field, "1.25").is_empty());
    }
}
