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

#[cfg(test)]
mod tests {
    use super::timezone_suggestions_sync;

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
