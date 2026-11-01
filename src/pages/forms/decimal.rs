//! Unconstrained numeric fields on the forms page.

use common::field_type::FieldType;
use common::decimal::{format_decimal, parse_decimal_exact};
use tui_pages::canvas::{FieldSemantic, FieldSemanticDiagnostic};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecimalField;

impl DecimalField {
    pub fn from_field_type(data_type: &FieldType) -> Option<Self> {
        matches!(data_type, FieldType::Numeric).then_some(Self)
    }

    pub fn canonical_value(&self, raw: &str) -> Result<String, String> {
        if raw.trim().is_empty() {
            return Ok(String::new());
        }
        parse_decimal_exact(raw).map(|decimal| format_decimal(&decimal))
    }
}

impl FieldSemantic for DecimalField {
    fn diagnostics(&self, raw: &str) -> Vec<FieldSemanticDiagnostic> {
        if raw.trim().is_empty() {
            return Vec::new();
        }
        match parse_decimal_exact(raw) {
            Ok(_) => Vec::new(),
            Err(error) => vec![FieldSemanticDiagnostic::error(error)],
        }
    }
}

pub fn data_facts(_field: DecimalField, _raw: &str) -> Vec<(String, String)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unconstrained_numeric_builds_a_field() {
        assert_eq!(
            DecimalField::from_field_type(&FieldType::Numeric), Some(DecimalField)
        );
        assert_eq!(DecimalField::from_field_type(&FieldType::Text), None);
    }

    #[test]
    fn canonical_value_matches_the_server_parser() {
        let field = DecimalField;
        assert_eq!(field.canonical_value("12.50").unwrap(), "12.50");
        assert_eq!(field.canonical_value("").unwrap(), "");
        assert!(field.canonical_value("1e3").is_err());
    }
}
