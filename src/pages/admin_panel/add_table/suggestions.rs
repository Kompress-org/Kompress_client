use canvas::SuggestionItem;

const COLUMN_TYPES: &[&str] = &[
    "text",
    "string",
    "boolean",
    "timestamp",
    "timestamptz",
    "time",
    "money",
    "integer",
    "int",
    "biginteger",
    "bigint",
    "date",
    "decimal(10,2)",
];

pub fn column_type_suggestions_sync(query: &str) -> Vec<SuggestionItem> {
    let q = query.to_lowercase();
    COLUMN_TYPES
        .iter()
        .filter(|item| q.is_empty() || item.to_lowercase().starts_with(&q))
        .map(|item| SuggestionItem {
            display_text: (*item).to_string(),
            value_to_store: (*item).to_string(),
        })
        .collect()
}
