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
