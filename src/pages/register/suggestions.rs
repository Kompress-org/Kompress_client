// src/pages/register/suggestions.rs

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
    let query = query.to_lowercase();
    jiff::tz::db()
        .available()
        .filter(|timezone| {
            query.is_empty() || timezone.as_str().to_lowercase().starts_with(&query)
        })
        .map(|timezone| SuggestionItem {
            display_text: timezone.to_string(),
            value_to_store: timezone.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::timezone_suggestions_sync;

    #[test]
    fn timezone_suggestions_filter_iana_names_case_insensitively() {
        let suggestions = timezone_suggestions_sync("europe/brat");

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value_to_store, "Europe/Bratislava");
    }
}
