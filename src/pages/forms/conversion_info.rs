//! What a form knows about its converted money: which fields take part, what
//! this save would convert, and the proof behind a saved conversion.

use super::FormState;
use crate::pages::rates::state::PendingConversion;
use common::field_type::{AccountingField, FieldType};
use common::proto::komp_ac::common::Money;
use common::proto::komp_ac::table_definition::ColumnDefinition;
use common::proto::komp_ac::table_structure::TableColumn;
use std::collections::HashMap;

const CONVERSIONS: &str = "conversions";
const EVIDENCE: &str = "rate_evidence";

/// One amount that converts, by form field index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormConversion {
    pub amount: Option<usize>,
    pub amount_name: String,
    pub converted: Option<usize>,
    pub proof: Option<usize>,
    pub date: Option<usize>,
    pub date_name: String,
    /// Empty on accounting rows: they convert to the profile's accounting currency.
    pub target: String,
    pub fixed_currency: String,
    pub currency_field: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AmountStatus {
    Waiting,
    NothingToConvert(String),
    WillConvert,
}

/// A saved conversion, read from its proof row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProofDetails {
    pub conversion: HashMap<String, String>,
    pub evidence: Option<HashMap<String, String>>,
}

fn field_index(form: &FormState, name: &str) -> Option<usize> {
    form.fields.iter().position(|field| field.data_key == name)
}

fn links_to_conversions(column: &TableColumn) -> bool {
    FieldType::parse(&column.field_type)
        .is_ok_and(|kind| kind.link_target() == Some(CONVERSIONS))
}

fn is_money(column: &TableColumn) -> bool {
    FieldType::parse(&column.field_type).is_ok_and(|kind| kind.is_money())
}

fn currency_field(form: &FormState, column: Option<&TableColumn>) -> Option<usize> {
    column
        .filter(|column| !column.currency_column.is_empty())
        .and_then(|column| field_index(form, &column.currency_column))
}

/// Read the table's schema into the conversions its form shows.
pub fn from_schema(
    form: &FormState,
    columns: &[TableColumn],
    definitions: &[ColumnDefinition],
) -> Vec<FormConversion> {
    let mut found = Vec::new();
    for definition in definitions {
        let Some(conversion) = &definition.conversion else {
            continue;
        };
        let generated = |wanted: fn(&TableColumn) -> bool| {
            columns
                .iter()
                .find(|column| column.generated_from == definition.name && wanted(column))
        };
        let source = columns
            .iter()
            .find(|column| column.name == definition.name);
        found.push(FormConversion {
            amount: field_index(form, &definition.name),
            amount_name: definition.name.clone(),
            converted: generated(is_money).and_then(|column| field_index(form, &column.name)),
            proof: generated(links_to_conversions)
                .and_then(|column| field_index(form, &column.name)),
            date: field_index(form, &conversion.date_column),
            date_name: conversion.date_column.clone(),
            target: conversion.target_currency.clone(),
            fixed_currency: source
                .map(|column| column.currency.clone())
                .unwrap_or_default(),
            currency_field: currency_field(form, source),
        });
    }
    let accounting = AccountingField::Accounting.as_str();
    if let Some(proof) = columns
        .iter()
        .find(|column| column.generated_from == accounting && links_to_conversions(column))
    {
        let amount = columns
            .iter()
            .find(|column| column.generated_from == accounting && is_money(column));
        let date = columns.iter().find(|column| {
            column.generated_from == accounting
                && matches!(FieldType::parse(&column.field_type), Ok(FieldType::Date))
        });
        found.push(FormConversion {
            amount: amount.and_then(|column| field_index(form, &column.name)),
            amount_name: amount.map(|column| column.name.clone()).unwrap_or_default(),
            converted: None,
            proof: field_index(form, &proof.name),
            date: date.and_then(|column| field_index(form, &column.name)),
            date_name: date.map(|column| column.name.clone()).unwrap_or_default(),
            target: String::new(),
            fixed_currency: amount
                .map(|column| column.currency.clone())
                .unwrap_or_default(),
            currency_field: currency_field(form, amount),
        });
    }
    found
}

impl FormConversion {
    fn currency<'a>(&'a self, form: &'a FormState) -> &'a str {
        self.currency_field
            .and_then(|index| form.values.get(index))
            .map_or(self.fixed_currency.as_str(), |value| value.trim())
    }

    fn value<'a>(&self, form: &'a FormState, index: Option<usize>) -> &'a str {
        index
            .and_then(|index| form.values.get(index))
            .map_or("", |value| value.trim())
    }

    fn status(&self, form: &FormState) -> AmountStatus {
        let amount = self.value(form, self.amount);
        let currency = self.currency(form);
        if amount.is_empty() || currency.is_empty() {
            return AmountStatus::Waiting;
        }
        if !self.target.is_empty() && currency == self.target {
            return AmountStatus::NothingToConvert(self.target.clone());
        }
        if self.date.is_some() && self.value(form, self.date).is_empty() {
            return AmountStatus::Waiting;
        }
        AmountStatus::WillConvert
    }
}

impl FormState {
    /// The amounts this row would convert if saved now.
    pub fn pending_conversions(&self, accounting_currency: &str) -> Vec<PendingConversion> {
        self.conversions
            .iter()
            .filter(|conversion| conversion.amount.is_some())
            .filter(|conversion| conversion.status(self) == AmountStatus::WillConvert)
            .filter_map(|conversion| {
                let target = if conversion.target.is_empty() {
                    accounting_currency
                } else {
                    conversion.target.as_str()
                };
                let currency = conversion.currency(self);
                if currency == target {
                    return None;
                }
                let basis_date = match (conversion.date, conversion.value(self, conversion.date)) {
                    (Some(index), date) if !date.is_empty() => {
                        self.canonical_server_value(index, date).ok()?
                    }
                    _ => jiff::Zoned::now().date().to_string(),
                };
                Some(PendingConversion {
                    label: conversion.amount_name.clone(),
                    original: Money {
                        amount: conversion.value(self, conversion.amount).to_string(),
                        currency: currency.to_string(),
                    },
                    target_currency: target.to_string(),
                    basis_date,
                })
            })
            .collect()
    }

    fn proof_id(&self, conversion: &FormConversion) -> Option<i64> {
        conversion
            .value(self, conversion.proof)
            .parse::<i64>()
            .ok()
            .filter(|id| *id > 0)
    }

    /// Saved proofs not read yet; loaded with the row, never while drawing.
    pub fn pending_proof_ids(&self) -> Vec<i64> {
        self.conversions
            .iter()
            .filter_map(|conversion| self.proof_id(conversion))
            .filter(|id| !self.conversion_proofs.contains_key(id))
            .collect()
    }

    /// Data menu rows for a field that takes part in a conversion.
    pub fn conversion_data_menu(
        &self,
        field_index: usize,
    ) -> Option<(String, Vec<(String, String)>)> {
        let field = self.fields.get(field_index)?;
        let conversion = self.conversions.iter().find(|conversion| {
            conversion.amount == Some(field_index)
                || conversion.converted == Some(field_index)
                || conversion.proof == Some(field_index)
        })?;
        let rows = if self.waiting_conversion(field_index) {
            self.waiting_rows(conversion)
        } else if self.proof_id(conversion).is_some() {
            self.proof_rows(conversion)
        } else if conversion.amount == Some(field_index) {
            self.amount_rows(conversion)
        } else {
            self.proof_rows(conversion)
        };
        Some((field.display_name.clone(), rows))
    }

    pub fn waiting_conversion(&self, field: usize) -> bool {
        self.conversions.iter().any(|conversion| {
            (conversion.amount == Some(field) || conversion.converted == Some(field))
                && conversion.converted.is_some()
                && conversion.value(self, conversion.converted).is_empty()
                && conversion.status(self) == AmountStatus::WillConvert
        })
    }

    /// What a saved amount without a rate is waiting for.
    fn waiting_rows(&self, conversion: &FormConversion) -> Vec<(String, String)> {
        let mut rows = vec![
            (
                crate::tr!("conversion-info-original"),
                format!("{} {}", conversion.value(self, conversion.amount), conversion.currency(self)),
            ),
            (crate::tr!("conversion-info-converts-to"), self.target_label(conversion)),
        ];
        if let Some(index) = conversion.date {
            let date = conversion.value(self, Some(index));
            let date = self.canonical_server_value(index, date).unwrap_or_else(|_| date.to_string());
            rows.push((crate::tr!("conversion-info-basis-date"), date));
        }
        rows.push((crate::tr!("conversion-info-converted"), crate::tr!("rate-waiting")));
        rows.push((crate::tr!("conversion-info-next"), crate::tr!("rate-waiting-next")));
        rows
    }

    fn target_label(&self, conversion: &FormConversion) -> String {
        if conversion.target.is_empty() {
            crate::tr!("conversion-info-accounting-currency")
        } else {
            conversion.target.clone()
        }
    }

    fn amount_rows(&self, conversion: &FormConversion) -> Vec<(String, String)> {
        let mut rows = vec![(crate::tr!("conversion-info-converts-to"), self.target_label(conversion))];
        if !conversion.date_name.is_empty() {
            rows.push((
                crate::tr!("conversion-info-date-from"),
                conversion.date_name.clone(),
            ));
        }
        let status = match conversion.status(self) {
            AmountStatus::Waiting => crate::tr!("conversion-info-waiting"),
            AmountStatus::NothingToConvert(currency) => {
                crate::tr!("conversion-info-nothing", "currency" => currency)
            }
            AmountStatus::WillConvert => crate::tr!("conversion-info-will-convert"),
        };
        rows.push((crate::tr!("conversion-info-status"), status));
        rows
    }

    fn proof_rows(&self, conversion: &FormConversion) -> Vec<(String, String)> {
        let Some(id) = self.proof_id(conversion) else {
            return vec![(
                crate::tr!("conversion-info-status"),
                crate::tr!("conversion-nothing-used"),
            )];
        };
        let Some(proof) = self.conversion_proofs.get(&id) else {
            return vec![(
                crate::tr!("conversion-info-details"),
                crate::tr!("conversion-info-unavailable"),
            )];
        };
        proof_rows(id, proof)
    }
}

fn amount_with_currency(
    row: &HashMap<String, String>,
    amount: &str,
    currency: &str,
) -> Option<String> {
    let amount = row.get(amount).filter(|value| !value.is_empty())?;
    let currency = row.get(currency).map_or("", String::as_str);
    Some(format!("{amount} {currency}"))
}

fn proof_rows(id: i64, proof: &ProofDetails) -> Vec<(String, String)> {
    let row = &proof.conversion;
    let from_evidence = |key: &str| {
        proof
            .evidence
            .as_ref()
            .and_then(|evidence| evidence.get(key))
            .filter(|value| !value.is_empty())
            .cloned()
    };
    let original_currency = row.get("original_currency").map_or("", String::as_str);
    let converted_currency = row.get("converted_currency").map_or("", String::as_str);
    let rate = match (from_evidence("source_units"), from_evidence("target_units")) {
        (Some(source), Some(target)) => Some(format!(
            "{source} {original_currency} = {target} {converted_currency}"
        )),
        _ => None,
    };
    let candidates = [
        (
            crate::tr!("conversion-info-original"),
            amount_with_currency(row, "original_amount", "original_currency"),
        ),
        (
            crate::tr!("conversion-info-converted"),
            amount_with_currency(row, "converted_amount", "converted_currency"),
        ),
        (crate::tr!("conversion-info-rate"), rate),
        (
            crate::tr!("conversion-info-source"),
            row.get("rate_source").cloned(),
        ),
        (
            crate::tr!("conversion-info-method"),
            from_evidence("method"),
        ),
        (
            crate::tr!("conversion-info-basis-date"),
            from_evidence("basis_date"),
        ),
        (
            crate::tr!("conversion-info-rate-date"),
            from_evidence("rate_date"),
        ),
        (
            crate::tr!("conversion-info-reason"),
            from_evidence("reason"),
        ),
        (
            crate::tr!("conversion-info-by"),
            row.get("selected_by_user_id").cloned(),
        ),
        (
            crate::tr!("conversion-info-at"),
            row.get("created_at").cloned(),
        ),
        (crate::tr!("conversion-info-proof"), Some(format!("#{id}"))),
    ];
    candidates
        .into_iter()
        .filter_map(|(label, value)| value.filter(|value| !value.is_empty()).map(|v| (label, v)))
        .collect()
}

fn proof_conversion(
    response: common::proto::komp_ac::tables_data::GetTableDataResponse,
) -> HashMap<String, String> {
    let mut conversion = response.data;
    if let Some((_, name)) = response.row_display_columns.iter()
        .zip(&response.row_display_values)
        .find(|(column, name)| column.as_str() == "selected_by_user_id" && !name.is_empty())
    {
        conversion.insert("selected_by_user_id".to_string(), name.clone());
    }
    conversion
}

/// Read the proof rows of the current record. A proof the user may not read
/// simply stays out of the cache and shows as unavailable.
pub async fn hydrate_proofs(
    grpc: &mut crate::services::grpc_client::GrpcClient,
    form: &mut FormState,
) {
    let profile = form.profile_name.clone();
    for id in form.pending_proof_ids() {
        let Ok(response) = grpc
            .get_table_data(profile.clone(), CONVERSIONS.to_string(), id)
            .await
        else {
            continue;
        };
        let conversion = proof_conversion(response);
        let evidence_id = conversion
            .get("metadata_id")
            .and_then(|value| value.parse::<i64>().ok());
        let evidence = match evidence_id {
            Some(evidence_id) => grpc
                .get_table_data(profile.clone(), EVIDENCE.to_string(), evidence_id)
                .await
                .ok()
                .map(|response| response.data),
            None => None,
        };
        form.conversion_proofs.insert(
            id,
            ProofDetails {
                conversion,
                evidence,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::forms::FieldDefinition;

    fn field(name: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: name.to_string(),
            display_name: name.to_string(),
            data_key: name.to_string(),
            field_type: FieldType::Text,
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    fn form() -> FormState {
        let mut form = FormState::new(
            "books".to_string(),
            "quotes".to_string(),
            [
                "Price",
                "Price in EUR",
                "Price conversion",
                "Quote date",
                "currency",
            ]
            .map(field)
            .to_vec(),
        );
        form.conversions = vec![FormConversion {
            amount: Some(0),
            amount_name: "Price".to_string(),
            converted: Some(1),
            proof: Some(2),
            date: Some(3),
            date_name: "Quote date".to_string(),
            target: "EUR".to_string(),
            fixed_currency: String::new(),
            currency_field: Some(4),
        }];
        form
    }

    fn status_row(form: &FormState, field: usize) -> String {
        let (_, rows) = form.conversion_data_menu(field).unwrap();
        rows.iter()
            .find(|(label, _)| *label == crate::tr!("conversion-info-status") || *label == crate::tr!("conversion-info-converted"))
            .map(|(_, value)| value.clone())
            .unwrap()
    }

    #[test]
    fn a_date_typed_in_the_users_order_reaches_the_server_as_iso() {
        let mut form = form();
        form.fields[3].field_type = common::field_type::FieldType::Date;
        form.set_jiff_date_order(tui_pages::canvas::JiffDateOrder::DayMonthYear);
        form.values[0] = "100".to_string();
        form.values[3] = "02112026".to_string();
        form.values[4] = "CZK".to_string();
        assert_eq!(form.pending_conversions("EUR")[0].basis_date, "2026-11-02");
    }

    #[test]
    fn amount_menu_says_what_will_happen() {
        let mut form = form();
        assert_eq!(status_row(&form, 0), crate::tr!("conversion-info-waiting"));
        form.values[0] = "100".to_string();
        form.values[4] = "EUR".to_string();
        assert!(status_row(&form, 0).contains("EUR"));
        assert!(form.pending_conversions("EUR").is_empty());
        form.values[4] = "CZK".to_string();
        assert_eq!(status_row(&form, 0), crate::tr!("conversion-info-waiting"));
        form.values[3] = "2026-11-02".to_string();
        assert_eq!(
            status_row(&form, 0),
            crate::tr!("rate-waiting")
        );
        let (_, rows) = form.conversion_data_menu(0).unwrap();
        assert!(rows.contains(&(crate::tr!("conversion-info-original"), "100 CZK".to_string())));
        assert!(rows.contains(&(crate::tr!("conversion-info-basis-date"), "2026-11-02".to_string())));
        let pending = form.pending_conversions("EUR");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].original.currency, "CZK");
        assert_eq!(pending[0].target_currency, "EUR");
        assert_eq!(pending[0].basis_date, "2026-11-02");
    }

    #[test]
    fn conversion_info_waiting_is_shown_on_both_amount_columns() {
        let mut form = form();
        form.id = 42;
        form.has_unsaved_changes = false;
        form.values[0] = "110.00".into();
        form.values[4] = "USD".into();
        form.values[3] = "2026-11-02".into();
        for field in [0, 1] {
            assert!(form.waiting_conversion(field));
            assert!(form.conversion_data_menu(field).unwrap().1.contains(&(
                crate::tr!("conversion-info-converted"), crate::tr!("rate-waiting"),
            )));
        }
        assert_eq!(form.pending_conversions("EUR").len(), 1);
        form.values[1] = "100.00".into();
        assert!(!form.waiting_conversion(0));
        assert!(!form.waiting_conversion(1));
        form.values[1].clear();
        form.values[3].clear();
        assert!(!form.waiting_conversion(0));
        form.values[3] = "2026-11-02".into();
        form.values[4] = "EUR".into();
        assert!(!form.waiting_conversion(0));
    }

    #[test]
    fn empty_proof_means_nothing_was_converted() {
        let form = form();
        assert_eq!(status_row(&form, 2), crate::tr!("conversion-nothing-used"));
    }

    #[test]
    fn unread_proof_is_reported_as_unavailable_and_queued() {
        let mut form = form();
        form.values[2] = "42".to_string();
        assert_eq!(form.pending_proof_ids(), [42]);
        let (_, rows) = form.conversion_data_menu(2).unwrap();
        assert_eq!(rows[0].1, crate::tr!("conversion-info-unavailable"));
    }

    #[test]
    fn conversion_selector_menu_shows_name_or_missing_users_id() {
        let id = "bd3a22cf-e055-4d88-8bf6-a34e29dc96dc";
        for name in [Some("alice"), None] {
            let response = common::proto::komp_ac::tables_data::GetTableDataResponse {
                data: HashMap::from([("selected_by_user_id".into(), id.into())]),
                row_display_columns: name.map(|_| vec!["selected_by_user_id".into()]).unwrap_or_default(),
                row_display_values: name.map(|name| vec![name.into()]).unwrap_or_default(),
                ..Default::default()
            };
            let proof = ProofDetails { conversion: proof_conversion(response), evidence: None };
            let rows = proof_rows(42, &proof);
            assert!(rows.contains(&(crate::tr!("conversion-info-by"), name.unwrap_or(id).into())));
            if name.is_some() {
                assert!(!rows.iter().any(|(_, value)| value.contains(id)));
            }
        }
    }

    #[test]
    fn saved_proof_lists_the_details_an_accountant_checks() {
        let mut form = form();
        form.values[2] = "42".to_string();
        let row = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect::<HashMap<_, _>>()
        };
        form.conversion_proofs.insert(
            42,
            ProofDetails {
                conversion: row(&[
                    ("original_amount", "2500"),
                    ("original_currency", "CZK"),
                    ("converted_amount", "100"),
                    ("converted_currency", "EUR"),
                    ("rate_source", "ecb"),
                ]),
                evidence: Some(row(&[
                    ("source_units", "25"),
                    ("target_units", "1"),
                    ("rate_date", "2026-11-01"),
                ])),
            },
        );
        let (_, rows) = form.conversion_data_menu(1).unwrap();
        assert_eq!(form.conversion_data_menu(0).unwrap().1, rows);
        let value = |key: &str| {
            let label = crate::tr!(key);
            rows.iter()
                .find(|(row_label, _)| *row_label == label)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(
            value("conversion-info-original").as_deref(),
            Some("2500 CZK")
        );
        assert_eq!(
            value("conversion-info-converted").as_deref(),
            Some("100 EUR")
        );
        assert_eq!(
            value("conversion-info-rate").as_deref(),
            Some("25 CZK = 1 EUR")
        );
        assert_eq!(value("conversion-info-source").as_deref(), Some("ecb"));
        assert_eq!(value("conversion-info-proof").as_deref(), Some("#42"));
        assert_eq!(value("conversion-info-reason"), None);
    }
}
