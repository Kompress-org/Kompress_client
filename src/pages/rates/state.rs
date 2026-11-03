//! The screen that picks an exchange rate for one save of a form row.

use common::proto::komp_ac::common::{CurrencyConversionOptions, Money};
use common::proto::komp_ac::exchange_rates::{
    ExchangeRateDateRule, ExchangeRateSelection, ExchangeRateSource,
};
use rust_decimal::Decimal;
use std::collections::HashMap;
use tui_pages::canvas::{
    DataProvider, FieldVisibility, FieldVisibilityContext, FormEditor, SuggestionItem,
    SuggestionTrigger,
};

const REASON_MAX_CHARS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Official,
    SavedCustom,
    Manual,
}

impl Source {
    const ALL: [Self; 3] = [Self::Official, Self::SavedCustom, Self::Manual];

    fn label(self) -> String {
        match self {
            Self::Official => crate::tr!("rate-source-official"),
            Self::SavedCustom => crate::tr!("rate-source-saved"),
            Self::Manual => crate::tr!("rate-source-manual"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateRule {
    PreviousPublication,
    OnOrBefore,
    SpecificDate,
}

impl DateRule {
    const ALL: [Self; 3] = [
        Self::PreviousPublication,
        Self::OnOrBefore,
        Self::SpecificDate,
    ];

    fn label(self) -> String {
        match self {
            Self::PreviousPublication => crate::tr!("rate-date-previous"),
            Self::OnOrBefore => crate::tr!("rate-date-on-or-before"),
            Self::SpecificDate => crate::tr!("rate-date-specific"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldKey {
    Source,
    DateRule,
    SpecificDate,
    ManualRate,
    Reason,
}

const FIELDS: [FieldKey; 5] = [
    FieldKey::Source,
    FieldKey::DateRule,
    FieldKey::SpecificDate,
    FieldKey::ManualRate,
    FieldKey::Reason,
];

/// One amount in the row that this save will convert.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingConversion {
    pub label: String,
    pub original: Money,
    pub target_currency: String,
    pub basis_date: String,
}

impl PendingConversion {
    pub fn foreign_currency(&self, accounting: &str) -> String {
        if self.original.currency == accounting {
            self.target_currency.clone()
        } else {
            self.original.currency.clone()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RateForm {
    source: String,
    date_rule: String,
    specific_date: String,
    manual_rate: String,
    reason: String,
    rate_label: String,
    labels: Vec<String>,
}

impl RateForm {
    fn new(rate_label: String) -> Self {
        let mut form = Self {
            source: Source::Official.label(),
            date_rule: DateRule::PreviousPublication.label(),
            rate_label,
            ..Self::default()
        };
        form.refresh_labels();
        form
    }

    fn parsed_source(&self) -> Result<Source, String> {
        Source::ALL
            .into_iter()
            .find(|source| source.label() == self.source.trim())
            .ok_or_else(|| crate::tr!("rate-error-source"))
    }

    fn parsed_date_rule(&self) -> Result<DateRule, String> {
        DateRule::ALL
            .into_iter()
            .find(|rule| rule.label() == self.date_rule.trim())
            .ok_or_else(|| crate::tr!("rate-error-date-rule"))
    }

    fn manual(&self) -> bool {
        self.parsed_source() == Ok(Source::Manual)
    }

    fn needs_specific_date(&self) -> bool {
        self.manual() || self.parsed_date_rule() == Ok(DateRule::SpecificDate)
    }

    fn visible(&self, key: FieldKey) -> bool {
        match key {
            FieldKey::DateRule => !self.manual(),
            FieldKey::SpecificDate => self.needs_specific_date(),
            FieldKey::ManualRate => self.manual(),
            FieldKey::Source | FieldKey::Reason => true,
        }
    }

    fn refresh_labels(&mut self) {
        let reason_required = self.needs_specific_date();
        self.labels = FIELDS
            .iter()
            .map(|key| match key {
                FieldKey::Source => crate::tr!("rate-field-source"),
                FieldKey::DateRule => crate::tr!("rate-field-date"),
                FieldKey::SpecificDate => format!("{} *", crate::tr!("rate-field-specific-date")),
                FieldKey::ManualRate => format!("{} *", self.rate_label),
                FieldKey::Reason if reason_required => {
                    format!("{} *", crate::tr!("rate-field-reason"))
                }
                FieldKey::Reason => crate::tr!("rate-field-reason"),
            })
            .collect();
    }

    fn value(&self, key: FieldKey) -> &str {
        match key {
            FieldKey::Source => &self.source,
            FieldKey::DateRule => &self.date_rule,
            FieldKey::SpecificDate => &self.specific_date,
            FieldKey::ManualRate => &self.manual_rate,
            FieldKey::Reason => &self.reason,
        }
    }

    /// Turn what was typed into the server's typed selection.
    pub fn selection(&self) -> Result<ExchangeRateSelection, String> {
        let source = self.parsed_source()?;
        let date_rule = if source == Source::Manual {
            DateRule::SpecificDate
        } else {
            self.parsed_date_rule()?
        };
        let reason = self.reason.trim().to_string();
        if reason.chars().count() > REASON_MAX_CHARS {
            return Err(crate::tr!("rate-error-reason-long"));
        }
        let specific_rate_date = if date_rule == DateRule::SpecificDate {
            let date = self.specific_date.trim();
            date.parse::<jiff::civil::Date>()
                .map_err(|_| crate::tr!("rate-error-date"))?;
            if reason.is_empty() {
                return Err(crate::tr!("rate-error-reason"));
            }
            Some(date.to_string())
        } else {
            None
        };
        let manual_foreign_units = if source == Source::Manual {
            let rate = self.manual_rate.trim();
            let parsed = rate
                .parse::<Decimal>()
                .map_err(|_| crate::tr!("rate-error-rate"))?;
            if parsed <= Decimal::ZERO {
                return Err(crate::tr!("rate-error-rate"));
            }
            Some(rate.to_string())
        } else {
            None
        };
        Ok(ExchangeRateSelection {
            date_rule: match date_rule {
                DateRule::PreviousPublication => ExchangeRateDateRule::PreviousPublication,
                DateRule::OnOrBefore => ExchangeRateDateRule::OnOrBeforeDate,
                DateRule::SpecificDate => ExchangeRateDateRule::SpecificPublicationDate,
            }
            .into(),
            source: match source {
                Source::Official => ExchangeRateSource::Official,
                Source::SavedCustom => ExchangeRateSource::SavedCustom,
                Source::Manual => ExchangeRateSource::Manual,
            }
            .into(),
            specific_rate_date,
            manual_foreign_units,
            reason,
            rate_source_id: None,
        })
    }
}

/// Wrap a selection the way the server's conversion module reads it.
pub fn conversion_options(
    selection: &ExchangeRateSelection,
) -> Result<CurrencyConversionOptions, String> {
    let options_json = serde_json::to_string(selection).map_err(|error| error.to_string())?;
    Ok(CurrencyConversionOptions {
        module_id: "exchange_rates".to_string(),
        options_json,
    })
}

impl DataProvider for RateForm {
    fn field_count(&self) -> usize {
        FIELDS.len()
    }

    fn field_name(&self, index: usize) -> &str {
        self.labels.get(index).map_or("", String::as_str)
    }

    fn field_value(&self, index: usize) -> &str {
        FIELDS.get(index).map_or("", |key| self.value(*key))
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        let Some(key) = FIELDS.get(index).copied() else {
            return;
        };
        match key {
            FieldKey::Source => self.source = value,
            FieldKey::DateRule => self.date_rule = value,
            FieldKey::SpecificDate => self.specific_date = value,
            FieldKey::ManualRate => self.manual_rate = value,
            FieldKey::Reason => self.reason = value,
        }
        self.refresh_labels();
    }

    fn field_visibility(
        &self,
        field_index: usize,
        _context: FieldVisibilityContext,
    ) -> FieldVisibility {
        if FIELDS
            .get(field_index)
            .is_some_and(|key| self.visible(*key))
        {
            FieldVisibility::Visible
        } else {
            FieldVisibility::Hidden
        }
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        matches!(
            FIELDS.get(field_index),
            Some(FieldKey::Source | FieldKey::DateRule)
        )
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if self.supports_suggestions(field_index) {
            SuggestionTrigger::WhenFieldStarts
        } else {
            SuggestionTrigger::None
        }
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        let labels: Vec<String> = match FIELDS.get(field_index) {
            Some(FieldKey::Source) => Source::ALL.iter().map(|item| item.label()).collect(),
            Some(FieldKey::DateRule) => DateRule::ALL.iter().map(|item| item.label()).collect(),
            _ => Vec::new(),
        };
        let query = query.trim().to_lowercase();
        labels
            .into_iter()
            .filter(|label| {
                *label == self.field_value(field_index) || label.to_lowercase().contains(&query)
            })
            .map(|label| SuggestionItem {
                display_text: label.clone(),
                value_to_store: label,
            })
            .collect()
    }
}

/// The preview lines a save was confirmed against.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmedPreview {
    pub selection: ExchangeRateSelection,
    pub lines: Vec<String>,
}

pub struct RatePage {
    pub form_path: String,
    pub profile: String,
    pub accounting_currency: String,
    pub pending: Vec<PendingConversion>,
    pub editor: FormEditor<RateForm>,
    pub preview: Option<ConfirmedPreview>,
    pub error: Option<String>,
}

impl RatePage {
    pub fn new(
        form_path: String,
        profile: String,
        accounting_currency: String,
        pending: Vec<PendingConversion>,
    ) -> Self {
        let foreign = pending
            .first()
            .map(|item| item.foreign_currency(&accounting_currency))
            .unwrap_or_default();
        let rate_label = crate::tr!(
            "rate-field-manual",
            "foreign" => foreign,
            "accounting" => accounting_currency.clone()
        );
        Self {
            form_path,
            profile,
            accounting_currency,
            pending,
            editor: FormEditor::new(RateForm::new(rate_label)),
            preview: None,
            error: None,
        }
    }

    /// A preview only stands for the choices it was made from.
    pub fn fresh(&self, selection: &ExchangeRateSelection) -> bool {
        self.preview
            .as_ref()
            .is_some_and(|preview| &preview.selection == selection)
    }
}

#[derive(Default)]
pub struct Runtime {
    pub pages: HashMap<String, RatePage>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> RateForm {
        RateForm::new("CZK per 1 EUR".to_string())
    }

    #[test]
    fn automatic_official_rate_needs_nothing_else() {
        let selection = form().selection().unwrap();
        assert_eq!(selection.source, i32::from(ExchangeRateSource::Official));
        assert_eq!(
            selection.date_rule,
            i32::from(ExchangeRateDateRule::PreviousPublication)
        );
        assert_eq!(selection.manual_foreign_units, None);
        assert_eq!(selection.specific_rate_date, None);
    }

    #[test]
    fn manual_rate_shows_only_its_fields_and_requires_all_of_them() {
        let mut form = form();
        form.set_field_value(0, Source::Manual.label());
        assert!(!form.visible(FieldKey::DateRule));
        assert!(form.visible(FieldKey::SpecificDate));
        assert!(form.visible(FieldKey::ManualRate));
        assert!(form.selection().is_err());
        form.specific_date = "2026-11-02".to_string();
        form.reason = "Bank quote".to_string();
        assert!(form.selection().is_err());
        form.manual_rate = "0".to_string();
        assert!(form.selection().is_err());
        form.manual_rate = "25.5".to_string();
        let selection = form.selection().unwrap();
        assert_eq!(selection.source, i32::from(ExchangeRateSource::Manual));
        assert_eq!(selection.manual_foreign_units.as_deref(), Some("25.5"));
        assert_eq!(selection.specific_rate_date.as_deref(), Some("2026-11-02"));
    }

    #[test]
    fn specific_date_appears_only_for_that_rule() {
        let mut form = form();
        assert!(!form.visible(FieldKey::SpecificDate));
        form.set_field_value(1, DateRule::SpecificDate.label());
        assert!(form.visible(FieldKey::SpecificDate));
        form.specific_date = "not a date".to_string();
        form.reason = "x".to_string();
        assert!(form.selection().is_err());
    }

    #[test]
    fn options_carry_the_exchange_rates_module() {
        let options = conversion_options(&form().selection().unwrap()).unwrap();
        assert_eq!(options.module_id, "exchange_rates");
        assert!(!options.options_json.is_empty());
    }
}
