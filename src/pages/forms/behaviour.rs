//! What each field of a new row is filled with.
//!
//! Everything here is a function of its arguments: the caller passes the row it
//! left, what the user last typed, and today's date, and gets back the values to
//! write. The runtime uses it when a new row appears.

use common::carry::{CarryDestination, CarryRule, CarryTransfer};
use std::collections::{BTreeMap, HashMap};

pub fn carry_fields<'a>(
    transfers: &'a [CarryTransfer],
    destination: &CarryDestination,
) -> Option<&'a BTreeMap<String, CarryRule>> {
    transfers.iter()
        .find(|transfer| &transfer.destination == destination)
        .map(|transfer| &transfer.fields)
}

pub fn set_carry_fields(
    transfers: &mut Vec<CarryTransfer>,
    destination: CarryDestination,
    fields: BTreeMap<String, CarryRule>,
) {
    transfers.retain(|transfer| transfer.destination != destination);
    if !fields.is_empty() {
        transfers.push(CarryTransfer { destination, fields });
        common::carry::sort(transfers);
    }
}

/// One field of the row being filled, as it stands after the row was blanked
/// and any filter-locked values were restored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewRowField<'a> {
    pub data_key: &'a str,
    /// Value already in the field. A field that holds something is left alone —
    /// that covers filter-locked values and the defaults a new row installs.
    pub current: &'a str,
    /// Computed, filter-locked and reference-display fields are never written.
    pub writable: bool,
}

/// The row that was left, what the user last typed per field, and today.
#[derive(Debug, Clone, Copy)]
pub struct NewRowSources<'a> {
    pub last_row: &'a HashMap<String, String>,
    pub sticky: &'a HashMap<String, String>,
    /// Formatted the way the form displays dates, since it is written into a
    /// field as text.
    pub today: &'a str,
}

/// Values to write into a new row, one entry per field. `None` leaves the field
/// as it is.
pub fn resolve_new_row_values(
    fields: &[NewRowField<'_>],
    rules: &BTreeMap<String, CarryRule>,
    sources: &NewRowSources<'_>,
) -> Vec<Option<String>> {
    fields
        .iter()
        .map(|field| resolve_field(field, rules, sources))
        .collect()
}

fn resolve_field(
    field: &NewRowField<'_>,
    rules: &BTreeMap<String, CarryRule>,
    sources: &NewRowSources<'_>,
) -> Option<String> {
    if !field.writable {
        return None;
    }
    let rule = rules.get(field.data_key)?;
    if rule == &CarryRule::Clear {
        return (!field.current.is_empty()).then(String::new);
    }
    // A field that already holds something keeps it: filter-locked values and the
    // defaults a new row installs both outrank a rule.
    if !field.current.is_empty() {
        return None;
    }

    let value = match rule {
        CarryRule::Clear => return None,
        CarryRule::Copy { source } => sources.last_row.get(source).cloned(),
        CarryRule::Sticky => sources.sticky.get(field.data_key).cloned(),
        CarryRule::Increment { source } => sources
            .last_row
            .get(source)
            .and_then(|value| increment_trailing_number(value)),
        CarryRule::Today => Some(sources.today.to_string()),
    }?;
    (!value.is_empty()).then_some(value)
}

/// Raise the trailing run of digits by one, keeping its width so `INV-009`
/// becomes `INV-010`. `None` when the value ends in no digits at all.
pub fn increment_trailing_number(value: &str) -> Option<String> {
    let digits_start = value
        .char_indices()
        .rev()
        .take_while(|(_, character)| character.is_ascii_digit())
        .map(|(index, _)| index)
        .last()?;
    let (prefix, digits) = value.split_at(digits_start);
    let width = digits.len();
    let next = digits.parse::<u128>().ok()?.checked_add(1)?;
    Some(format!("{prefix}{next:0width$}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::carry::CarryRuleKind;

    fn behaviour(rules: &[(&str, &str)]) -> BTreeMap<String, CarryRule> {
        rules.iter()
            .map(|&(key, rule)| (
                key.to_string(),
                CarryRuleKind::parse(rule).expect("known rule").rule(key),
            ))
            .collect()
    }

    fn values(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    fn resolve(
        fields: &[NewRowField<'_>],
        rules: &BTreeMap<String, CarryRule>,
        last_row: &HashMap<String, String>,
        sticky: &HashMap<String, String>,
    ) -> Vec<Option<String>> {
        resolve_new_row_values(
            fields,
            rules,
            &NewRowSources {
                last_row,
                sticky,
                today: "2026-08-16",
            },
        )
    }

    fn field<'a>(data_key: &'a str, current: &'a str) -> NewRowField<'a> {
        NewRowField {
            data_key,
            current,
            writable: true,
        }
    }

    #[test]
    fn copy_sticky_increment_and_today_each_fill_their_field() {
        let config = behaviour(&[
            ("document_number", "copy"),
            ("item_code", "sticky"),
            ("line_number", "increment"),
            ("issue_date", "today"),
        ]);
        let fields = [
            field("document_number", ""),
            field("item_code", ""),
            field("line_number", ""),
            field("issue_date", ""),
            field("quantity", ""),
        ];

        let resolved = resolve(
            &fields,
            &config,
            &values(&[
                ("document_number", "2026/0417"),
                ("item_code", "SKU-1"),
                ("line_number", "3"),
            ]),
            &values(&[("item_code", "SKU-8841")]),
        );

        assert_eq!(
            resolved,
            vec![
                Some("2026/0417".to_string()),
                Some("SKU-8841".to_string()),
                Some("4".to_string()),
                Some("2026-08-16".to_string()),
                None,
            ]
        );
    }

    #[test]
    fn a_field_without_a_rule_is_left_alone() {
        let config = BTreeMap::new();
        let fields = [field("document_number", "")];

        let resolved = resolve(
            &fields,
            &config,
            &values(&[("document_number", "2026/0417")]),
            &HashMap::new(),
        );

        assert_eq!(resolved, vec![None]);
    }

    #[test]
    fn values_a_new_row_already_holds_outrank_their_rule() {
        let config = behaviour(&[("orders_id", "copy"), ("stock", "copy")]);
        let fields = [
            // What a filter locked, and the default a ledger field installs.
            NewRowField {
                data_key: "orders_id",
                current: "42",
                writable: false,
            },
            field("stock", "0"),
        ];

        let resolved = resolve(
            &fields,
            &config,
            &values(&[("orders_id", "7"), ("stock", "12")]),
            &HashMap::new(),
        );

        assert_eq!(resolved, vec![None, None]);
    }

    #[test]
    fn clear_empties_a_default_a_new_row_installed() {
        let config = behaviour(&[("stock", "clear")]);
        let fields = [field("stock", "0")];

        let resolved = resolve(&fields, &config, &HashMap::new(), &HashMap::new());

        assert_eq!(resolved, vec![Some(String::new())]);
    }

    #[test]
    fn clear_leaves_a_field_that_is_already_empty() {
        let config = behaviour(&[("stock", "clear")]);
        let fields = [field("stock", "")];

        let resolved = resolve(&fields, &config, &HashMap::new(), &HashMap::new());

        assert_eq!(resolved, vec![None]);
    }

    #[test]
    fn a_missing_or_empty_source_fills_nothing() {
        let config = behaviour(&[("document_number", "copy"), ("item_code", "sticky")]);
        let fields = [field("document_number", ""), field("item_code", "")];

        let resolved = resolve(
            &fields,
            &config,
            &values(&[("document_number", "")]),
            &HashMap::new(),
        );

        assert_eq!(resolved, vec![None, None]);
    }

    #[test]
    fn increment_keeps_the_width_and_the_prefix() {
        assert_eq!(
            increment_trailing_number("2026/0417"),
            Some("2026/0418".to_string())
        );
        assert_eq!(
            increment_trailing_number("INV-009"),
            Some("INV-010".to_string())
        );
        assert_eq!(increment_trailing_number("3"), Some("4".to_string()));
        assert_eq!(increment_trailing_number("9"), Some("10".to_string()));
        assert_eq!(
            increment_trailing_number("A-1.9"),
            Some("A-1.10".to_string())
        );
    }

    #[test]
    fn increment_needs_a_number_to_raise() {
        assert_eq!(increment_trailing_number("draft"), None);
        assert_eq!(increment_trailing_number(""), None);
    }
}
