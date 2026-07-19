// src/pages/register/suggestions.rs

use nucleo::{
    Config, Matcher,
    pattern::{CaseMatching, Normalization, Pattern},
};
use tui_pages::canvas::SuggestionItem;

const ROLES: &[&str] = &["admin", "moderator", "accountant", "viewer"];

pub fn role_suggestions_sync(query: &str) -> Vec<SuggestionItem> {
    let q = query.to_lowercase();
    ROLES
        .iter()
        .filter(|r| q.is_empty() || r.to_lowercase().starts_with(&q))
        .map(|r| SuggestionItem {
            display_text: (*r).to_string(),
            value_to_store: (*r).to_string(),
        })
        .collect()
}

pub fn timezone_suggestions_sync(query: &str) -> Vec<SuggestionItem> {
    let timezones = jiff::tz::db()
        .available()
        .map(|timezone| timezone.to_string());
    let pattern = Pattern::parse(
        query.trim(),
        CaseMatching::Ignore,
        Normalization::Smart,
    );
    let mut matcher = Matcher::new(Config::DEFAULT.match_paths());

    pattern
        .match_list(timezones, &mut matcher)
        .into_iter()
        .map(|(timezone, _score)| SuggestionItem {
            display_text: timezone.clone(),
            value_to_store: timezone,
        })
        .collect()
}

pub fn phone_country_suggestions_sync(query: &str) -> Vec<SuggestionItem> {
    let query = query.trim().to_ascii_uppercase();
    isocountry::CountryCode::iter_alpha2()
        .filter(|code| query.is_empty() || code.alpha2().starts_with(&query))
        .map(|code| SuggestionItem {
            display_text: code.alpha2().to_string(),
            value_to_store: code.alpha2().to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{phone_country_suggestions_sync, timezone_suggestions_sync};

    #[test]
    fn phone_country_suggestions_match_iso_codes_case_insensitively() {
        let suggestions = phone_country_suggestions_sync("sk");

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value_to_store, "SK");
    }

    #[test]
    fn phone_country_suggestions_use_all_iso_country_codes() {
        assert_eq!(phone_country_suggestions_sync("").len(), 249);
    }

    #[test]
    fn timezone_suggestions_match_partial_city_names() {
        let suggestions = timezone_suggestions_sync("bratis");

        assert!(
            suggestions
                .iter()
                .any(|item| item.value_to_store == "Europe/Bratislava")
        );
    }

    #[test]
    fn timezone_suggestions_match_multiple_fuzzy_terms() {
        let suggestions = timezone_suggestions_sync("eur brat");

        assert_eq!(suggestions[0].value_to_store, "Europe/Bratislava");
    }

    #[test]
    fn timezone_suggestions_match_city_names_with_spaces() {
        let suggestions = timezone_suggestions_sync("new york");

        assert!(
            suggestions
                .iter()
                .any(|item| item.value_to_store == "America/New_York")
        );
    }
}
