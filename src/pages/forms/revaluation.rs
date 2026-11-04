use super::FormState;
use common::field_type::{AccountingField, ExchangeRatesField, FieldType, RateMode};
use tui_pages::canvas::SuggestionItem;

pub(crate) const TABLE: &str = "fx_rules";

pub(crate) fn has_choices(field_type: &FieldType) -> bool {
    matches!(
        field_type,
        FieldType::ExchangeRates(ExchangeRatesField::RateMode) | FieldType::Accounting(
            AccountingField::AccountCurrency
                | AccountingField::RevaluationMode
                | AccountingField::RevaluationPolicy
                | AccountingField::RevaluationPeriod
        )
    )
}

pub(crate) fn suggestions(field_type: &FieldType, query: &str) -> Vec<SuggestionItem> {
    if *field_type == FieldType::Accounting(AccountingField::AccountCurrency) {
        return crate::pages::add_table::data::currency_suggestions(query);
    }
    let options: &[(&str, &str)] = match field_type {
        FieldType::ExchangeRates(ExchangeRatesField::RateMode) => &[
            (RateMode::None.as_str(), "rate-mode-none"),
            (RateMode::Date.as_str(), "rate-mode-date"),
            (RateMode::Rate.as_str(), "rate-mode-rate"),
            (RateMode::DateAndRate.as_str(), "rate-mode-date-and-rate"),
        ],
        FieldType::Accounting(AccountingField::RevaluationMode) => &[
            ("manual", "forms-fx-mode-manual"),
            ("automatic", "forms-fx-mode-automatic"),
            ("not_applicable", "forms-fx-mode-not-applicable"),
        ],
        FieldType::Accounting(AccountingField::RevaluationPolicy) => &[
            ("official", "forms-fx-policy-official"),
            ("saved_custom", "forms-fx-policy-custom"),
        ],
        FieldType::Accounting(AccountingField::RevaluationPeriod) => &[
            ("year", "forms-fx-period-year"),
            ("period", "forms-fx-period-every"),
        ],
        _ => &[],
    };
    let query = query.trim().to_lowercase();
    options
        .iter()
        .map(|(value, key)| SuggestionItem::new(crate::tr!(*key), *value))
        .filter(|item| {
            query.is_empty()
                || item.value_to_store.contains(&query)
                || item.display_text.to_lowercase().contains(&query)
        })
        .collect()
}

pub(crate) fn apply_labels(form: &mut FormState) {
    if form.table_name != TABLE {
        return;
    }
    for field in &mut form.fields {
        let key = match field.data_key.as_str() {
            "account" => "forms-fx-account",
            "mode" => "forms-fx-mode",
            "reason" => "forms-fx-reason",
            "adjustment_account" => "forms-fx-adjustment",
            "gain_account" => "forms-fx-gain",
            "loss_account" => "forms-fx-loss",
            "policy" => "forms-fx-policy",
            "rate_source" => "forms-fx-source",
            "period" => "forms-fx-period",
            _ => continue,
        };
        field.display_name = crate::tr!(key);
    }
}

pub(crate) fn help(form: &FormState, field_index: usize) -> Option<String> {
    if form.is_search {
        return None;
    }
    let field = form.fields.get(field_index)?;
    if field.field_type == FieldType::Accounting(AccountingField::AccountCurrency) {
        return Some(crate::tr!("forms-fx-currency-help"));
    }
    if form.table_name != TABLE {
        return None;
    }
    let key = match field.data_key.as_str() {
        "account" => "forms-fx-account-help",
        "adjustment_account" => "forms-fx-adjustment-help",
        "gain_account" | "loss_account" => "forms-fx-destination-help",
        "reason" => "forms-fx-reason-help",
        "policy" => "forms-fx-policy-help",
        "rate_source" => "forms-fx-source-help",
        "period" => "forms-fx-period-help",
        _ => match value(form, "mode") {
            "manual" => "forms-fx-manual-help",
            "automatic" => "forms-fx-automatic-help",
            "not_applicable" => "forms-fx-not-applicable-help",
            _ => "forms-fx-unconfigured-help",
        },
    };
    Some(crate::tr!(key))
}

fn value<'a>(form: &'a FormState, key: &str) -> &'a str {
    form.fields
        .iter()
        .position(|field| field.data_key == key)
        .and_then(|index| form.values.get(index))
        .map(String::as_str)
        .unwrap_or_default()
}

pub(crate) fn validate(form: &FormState) -> Result<(), String> {
    if form.table_name != TABLE || form.is_search {
        return Ok(());
    }
    let valid_link = |key| value(form, key).parse::<i64>().is_ok_and(|id| id > 0);
    if !valid_link("account") {
        return Err(crate::tr!("forms-fx-select-account"));
    }
    let mode = value(form, "mode");
    match mode {
        "manual" | "automatic" => {}
        "not_applicable" if !value(form, "reason").trim().is_empty() => {}
        "not_applicable" => return Err(crate::tr!("forms-fx-reason-required")),
        _ => return Err(crate::tr!("forms-fx-mode-required")),
    }
    let destinations = ["adjustment_account", "gain_account", "loss_account"];
    if mode == "automatic" {
        if !destinations.iter().all(|key| valid_link(key)) {
            return Err(crate::tr!("forms-fx-destinations-required"));
        }
        let [adjustment, gain, loss] = destinations.map(|key| value(form, key));
        if adjustment.parse::<i64>().ok() == gain.parse::<i64>().ok()
            || adjustment.parse::<i64>().ok() == loss.parse::<i64>().ok()
            || gain.parse::<i64>().ok() == loss.parse::<i64>().ok()
        {
            return Err(crate::tr!("forms-fx-destinations-distinct"));
        }
        if !matches!(value(form, "policy"), "official" | "saved_custom") {
            return Err(crate::tr!("forms-fx-policy-required"));
        }
        if !matches!(value(form, "period"), "" | "year" | "period") {
            return Err(crate::tr!("forms-fx-period-invalid"));
        }
    } else if destinations
        .into_iter()
        .chain(["policy", "rate_source", "period"])
        .any(|key| !value(form, key).is_empty())
    {
        return Err(crate::tr!("forms-fx-clear-automatic"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::forms::FieldDefinition;
    use common::proto::komp_ac::search::search_response::Hit;
    use tui_pages::canvas::{DataProvider, SuggestionQuery, SuggestionTrigger};

    fn form() -> FormState {
        let fields = [
            ("account", "link(ledger_accounts)"),
            ("mode", "account_revaluation_mode"),
            ("reason", "text"),
            ("adjustment_account", "link(ledger_accounts)"),
            ("gain_account", "link(ledger_accounts)"),
            ("loss_account", "link(ledger_accounts)"),
            ("policy", "account_revaluation_policy"),
            ("rate_source", "account_revaluation_source"),
            ("period", "account_revaluation_period"),
        ]
        .into_iter()
        .map(|(key, kind)| FieldDefinition {
            original_display_name: key.to_string(),
            display_name: key.to_string(),
            data_key: key.to_string(),
            field_type: common::field_type::FieldType::parse(kind).unwrap(),
            is_link: FieldType::parse(kind).unwrap().link_target().is_some(),
            link_target_table: FieldType::parse(kind).unwrap().link_target().map(str::to_string),
            is_computed: false,
        })
        .collect();
        FormState::new("books".to_string(), TABLE.to_string(), fields)
    }

    #[test]
    fn choices_use_canvas_suggestions_and_do_not_reuse_account_hits() {
        let mut form = form();
        form.autocomplete_suggestions.push(Hit {
            id: 42,
            ..Default::default()
        });
        assert!(form.supports_suggestions(1));
        assert_eq!(
            form.suggestion_trigger(1),
            SuggestionTrigger::WhenFieldStarts
        );
        let choices = form.fetch_suggestions_sync(1, "AUTOMATIC");
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].value_to_store, "automatic");
        form.accept_suggestion(1, 0, &choices[0], &SuggestionQuery::whole_field(""));
        assert_eq!(form.field_value(1), "automatic");
        assert!(!form.link_display_map.contains_key(&1));
        assert!(form.has_unsaved_changes());
        assert!(form.supports_suggestions(0));
        assert!(form.supports_suggestions(3));
        assert!(!form.supports_suggestions(2));
    }

    #[test]
    fn rate_choices_and_currency_choices_store_server_values() {
        assert_eq!(
            suggestions(&FieldType::Accounting(AccountingField::RevaluationPolicy), "saved")[0].value_to_store,
            "saved_custom"
        );
        assert_eq!(
            suggestions(&FieldType::Accounting(AccountingField::RevaluationPeriod), "year")[0].value_to_store,
            "year"
        );
        assert_eq!(
            suggestions(&FieldType::Accounting(AccountingField::AccountCurrency), "czk")[0].value_to_store,
            "CZK"
        );
        assert!(suggestions(&FieldType::Text, "").is_empty());
    }

    #[test]
    fn labels_leave_api_keys_and_link_targets_intact() {
        let mut form = form();
        let fields = form.fields.clone();
        apply_labels(&mut form);
        for (before, after) in fields.iter().zip(&form.fields) {
            assert_eq!(before.data_key, after.data_key);
            assert_eq!(before.original_display_name, after.original_display_name);
            assert_eq!(before.link_target_table, after.link_target_table);
        }
    }

    #[test]
    fn manual_exemption_and_automatic_rules_require_explicit_valid_configuration() {
        let mut form = form();
        form.set_field_value(0, "1".into());
        assert!(validate(&form).is_err());
        form.set_field_value(1, "manual".into());
        assert!(validate(&form).is_ok());
        form.set_field_value(1, "not_applicable".into());
        form.set_field_value(2, "  ".into());
        assert!(validate(&form).is_err());
        form.set_field_value(2, "Accountant's classification".into());
        assert!(validate(&form).is_ok());
        form.set_field_value(1, "automatic".into());
        assert!(validate(&form).is_err());
        for (index, value) in [(3, "2"), (4, "3"), (5, "4"), (6, "official")] {
            form.set_field_value(index, value.into());
        }
        assert!(validate(&form).is_ok());
        form.set_field_value(5, "03".into());
        assert!(validate(&form).is_err());
        form.set_field_value(5, "4".into());
        form.set_field_value(8, "monthly".into());
        assert!(validate(&form).is_err());
        form.set_field_value(8, "period".into());
        assert!(validate(&form).is_ok());
        form.set_field_value(1, "manual".into());
        assert!(validate(&form).is_err());
        for index in [3, 4, 5, 6, 7, 8] {
            form.set_field_value(index, String::new());
        }
        assert!(validate(&form).is_ok());
    }

    #[test]
    fn other_tables_and_search_forms_are_not_revaluation_validated() {
        let mut form = form();
        form.is_search = true;
        assert!(validate(&form).is_ok());
        assert!(help(&form, 1).is_none());
        form.is_search = false;
        form.table_name = "other".into();
        assert!(validate(&form).is_ok());
        assert!(help(&form, 1).is_none());
    }
}
