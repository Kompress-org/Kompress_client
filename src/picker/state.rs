use canvas::{TextInputEventOutcome, TextInputState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerField {
    pub key: String,
    pub value: String,
}

impl PickerField {
    pub fn new<K: Into<String>, V: Into<String>>(key: K, value: V) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerScope {
    pub token: String,
    pub label: String,
    pub field_keys: Vec<String>,
}

impl PickerScope {
    pub fn new<T: Into<String>, L: Into<String>>(
        token: T,
        label: L,
        field_keys: Vec<String>,
    ) -> Self {
        Self {
            token: token.into(),
            label: label.into(),
            field_keys,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickerEntry {
    pub label: String,
    pub preview_lines: Vec<String>,
    pub fields: Vec<PickerField>,
}

impl PickerEntry {
    pub fn new<L: Into<String>>(label: L, preview_lines: Vec<String>) -> Self {
        let label = label.into();
        Self {
            fields: vec![PickerField::new("label", label.clone())],
            label,
            preview_lines,
        }
    }

    pub fn with_fields(mut self, fields: Vec<PickerField>) -> Self {
        self.fields.extend(fields);
        self
    }
}

pub struct PickerData {
    pub title: Option<String>,
    pub input: TextInputState,
    pub query_placeholder: String,
    pub source_entries: Vec<PickerEntry>,
    pub filtered_indices: Vec<usize>,
    pub selected_filtered_index: Option<usize>,
    pub empty_preview: String,
    pub scopes: Vec<PickerScope>,
}

impl PickerData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_entries(entries: Vec<PickerEntry>) -> Self {
        let mut picker = Self {
            source_entries: entries,
            ..Self::default()
        };
        picker.refresh_filter();
        picker
    }

    pub fn set_entries(&mut self, entries: Vec<PickerEntry>) {
        self.source_entries = entries;
        self.refresh_filter();
    }

    pub fn set_scopes(&mut self, scopes: Vec<PickerScope>) {
        self.scopes = scopes;
        self.refresh_filter();
    }

    pub fn set_selected_source_index(&mut self, source_index: Option<usize>) {
        self.selected_filtered_index = source_index.and_then(|source_index| {
            self.filtered_indices
                .iter()
                .position(|candidate| *candidate == source_index)
        });

        self.apply_selection_change();
    }

    pub fn push_char(&mut self, ch: char) {
        self.input.enter_edit_mode();
        let _ = self.input.insert_char(ch);
        self.refresh_filter();
    }

    pub fn pop_char(&mut self) {
        let _ = self.input.delete_backward();
        self.refresh_filter();
    }

    pub fn clear_input(&mut self) {
        self.input.set_text("");
        self.input.enter_edit_mode();
        self.refresh_filter();
    }

    pub fn input_ref(&self) -> &TextInputState {
        &self.input
    }

    pub fn input_mut(&mut self) -> &mut TextInputState {
        &mut self.input
    }

    pub fn refresh_filter(&mut self) {
        self.apply_query_change();
    }

    pub fn move_up(&mut self) {
        if let Some(index) = self.selected_filtered_index {
            if index > 0 {
                self.selected_filtered_index = Some(index - 1);
            }
        } else if !self.filtered_indices.is_empty() {
            self.selected_filtered_index = Some(0);
        }

        self.apply_selection_change();
    }

    pub fn move_down(&mut self) {
        if let Some(index) = self.selected_filtered_index {
            if index + 1 < self.filtered_indices.len() {
                self.selected_filtered_index = Some(index + 1);
            }
        } else if !self.filtered_indices.is_empty() {
            self.selected_filtered_index = Some(0);
        }

        self.apply_selection_change();
    }

    pub fn filtered_len(&self) -> usize {
        self.filtered_indices.len()
    }

    pub fn visible_entries(&self) -> impl Iterator<Item = (usize, &PickerEntry)> {
        self.filtered_indices
            .iter()
            .enumerate()
            .filter_map(|(filtered_index, source_index)| {
                self.source_entries
                    .get(*source_index)
                    .map(|entry| (filtered_index, entry))
            })
    }

    pub fn selected_entry(&self) -> Option<&PickerEntry> {
        self.selected_filtered_index
            .and_then(|filtered_index| self.filtered_indices.get(filtered_index))
            .and_then(|source_index| self.source_entries.get(*source_index))
    }

    pub fn count_label(&self) -> String {
        match self.selected_filtered_index {
            Some(index) if !self.filtered_indices.is_empty() => {
                format!("{}/{}", index + 1, self.filtered_indices.len())
            }
            _ => format!("0/{}", self.filtered_indices.len()),
        }
    }

    pub fn scope_hint(&self) -> String {
        if self.scopes.is_empty() {
            return String::new();
        }

        self.scopes
            .iter()
            .map(|scope| format!("%{}", scope.token))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn active_scope_label(&self) -> Option<String> {
        ParsedQuery::parse(&self.input.text(), &self.scopes)
            .scope
            .map(|scope| scope.label.clone())
    }

    pub fn paste(&mut self, text: &str) -> TextInputEventOutcome {
        let outcome = self.input.paste(text);
        if matches!(outcome, TextInputEventOutcome::Handled) {
            self.refresh_filter();
        }
        outcome
    }

    pub fn autocomplete_selected(&mut self) -> TextInputEventOutcome {
        let outcome = self.input.accept_suggestion_suffix();
        if matches!(outcome, TextInputEventOutcome::Handled) {
            self.refresh_filter();
        }
        outcome
    }

    fn apply_query_change(&mut self) {
        self.rebuild_filtered_indices();
        self.normalize_selection();
        self.recompute_inline_suggestion();
    }

    fn apply_selection_change(&mut self) {
        self.normalize_selection();
        self.recompute_inline_suggestion();
    }

    fn rebuild_filtered_indices(&mut self) {
        let query = self.input.text();
        let parsed_query = ParsedQuery::parse(&query, &self.scopes);
        self.filtered_indices = self
            .source_entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| parsed_query.matches(entry).then_some(index))
            .collect();
    }

    fn normalize_selection(&mut self) {
        self.selected_filtered_index = match self.selected_filtered_index {
            Some(index) if index < self.filtered_indices.len() => Some(index),
            _ if self.filtered_indices.is_empty() => None,
            _ => Some(0),
        };
    }

    fn autocomplete_suffix(&self) -> Option<String> {
        if ParsedQuery::parse(&self.input.text(), &self.scopes).scope.is_some() {
            return None;
        }

        let selected = self.selected_entry()?.label.as_str();
        let query = self.input.current_text();
        if query.is_empty() {
            return Some(selected.to_string());
        }

        let selected_lower = selected.to_lowercase();
        let query_lower = query.to_lowercase();
        if !selected_lower.starts_with(&query_lower) || selected.len() <= query.len() {
            return None;
        }

        Some(selected[query.len()..].to_string())
    }

    fn recompute_inline_suggestion(&mut self) {
        if let Some(suffix) = self.autocomplete_suffix() {
            self.input.set_suggestion_suffix(suffix);
        } else {
            self.input.clear_suggestion_suffix();
        }
    }
}

impl Default for PickerData {
    fn default() -> Self {
        let mut input = TextInputState::default();
        input.enter_edit_mode();
        Self {
            title: None,
            input,
            query_placeholder: String::new(),
            source_entries: Vec::new(),
            filtered_indices: Vec::new(),
            selected_filtered_index: None,
            empty_preview: String::new(),
            scopes: Vec::new(),
        }
    }
}

impl Clone for PickerData {
    fn clone(&self) -> Self {
        let mut input = TextInputState::default();
        input.set_text(self.input.text());
        input.enter_edit_mode();
        let mut picker = Self {
            title: self.title.clone(),
            input,
            query_placeholder: self.query_placeholder.clone(),
            source_entries: self.source_entries.clone(),
            filtered_indices: self.filtered_indices.clone(),
            selected_filtered_index: self.selected_filtered_index,
            empty_preview: self.empty_preview.clone(),
            scopes: self.scopes.clone(),
        };
        picker.recompute_inline_suggestion();
        picker
    }
}

impl PartialEq for PickerData {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.input.text() == other.input.text()
            && self.query_placeholder == other.query_placeholder
            && self.source_entries == other.source_entries
            && self.filtered_indices == other.filtered_indices
            && self.selected_filtered_index == other.selected_filtered_index
            && self.empty_preview == other.empty_preview
            && self.scopes == other.scopes
    }
}

impl Eq for PickerData {}

impl std::fmt::Debug for PickerData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickerData")
            .field("title", &self.title)
            .field("input_text", &self.input.text())
            .field("query_placeholder", &self.query_placeholder)
            .field("source_entries", &self.source_entries)
            .field("filtered_indices", &self.filtered_indices)
            .field("selected_filtered_index", &self.selected_filtered_index)
            .field("empty_preview", &self.empty_preview)
            .field("scopes", &self.scopes)
            .finish()
    }
}

#[derive(Debug, Clone)]
struct ParsedQuery<'a> {
    scope: Option<&'a PickerScope>,
    terms: Vec<String>,
}

impl<'a> ParsedQuery<'a> {
    fn parse(query: &'a str, scopes: &'a [PickerScope]) -> Self {
        let trimmed = query.trim();
        if let Some(scope_query) = trimmed.strip_prefix('%') {
            let (token, remainder) = scope_query
                .split_once(char::is_whitespace)
                .map(|(left, right)| (left, right.trim()))
                .unwrap_or((scope_query, ""));

            if let Some(scope) = scopes.iter().find(|scope| scope.token == token) {
                return Self {
                    scope: Some(scope),
                    terms: remainder
                        .split_whitespace()
                        .map(|term| term.to_lowercase())
                        .collect(),
                };
            }
        }

        Self {
            scope: None,
            terms: trimmed
                .split_whitespace()
                .map(|term| term.to_lowercase())
                .collect(),
        }
    }

    fn matches(&self, entry: &PickerEntry) -> bool {
        if self.terms.is_empty() {
            return true;
        }

        let searchable_values = if let Some(scope) = self.scope {
            let scoped: Vec<&str> = entry
                .fields
                .iter()
                .filter(|field| scope.field_keys.iter().any(|key| key == &field.key))
                .map(|field| field.value.as_str())
                .collect();

            if scoped.is_empty() {
                vec![entry.label.as_str()]
            } else {
                scoped
            }
        } else {
            entry
                .fields
                .iter()
                .map(|field| field.value.as_str())
                .collect()
        };

        self.terms.iter().all(|term| {
            searchable_values
                .iter()
                .any(|value| value.to_lowercase().contains(term))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_picker() -> PickerData {
        let entries = vec![
            PickerEntry::new("invoice", vec![]).with_fields(vec![
                PickerField::new("profile", "finance"),
                PickerField::new("dependency", "customer department"),
            ]),
            PickerEntry::new("customer", vec![]).with_fields(vec![
                PickerField::new("profile", "finance"),
                PickerField::new("dependency", ""),
            ]),
        ];

        let mut picker = PickerData::with_entries(entries);
        picker.set_scopes(vec![
            PickerScope::new("table", "Table", vec!["label".to_string()]),
            PickerScope::new("profile", "Profile", vec!["profile".to_string()]),
            PickerScope::new("dep", "Dependency", vec!["dependency".to_string()]),
        ]);
        picker
    }

    #[test]
    fn plain_query_filters_entries() {
        let mut picker = build_picker();
        picker.input.set_text("invoice");
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
    }

    #[test]
    fn scoped_query_filters_matching_field() {
        let mut picker = build_picker();
        picker.input.set_text("%dep department");
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
    }

    #[test]
    fn selects_matching_source_index_after_filtering() {
        let mut picker = build_picker();
        picker.set_selected_source_index(Some(1));

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("customer")
        );
    }

    #[test]
    fn selected_entry_exposes_inline_suffix_for_prefix_query() {
        let mut picker = build_picker();
        picker.input.set_text("inv");
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), Some("oice"));
    }

    #[test]
    fn autocomplete_selected_accepts_highlighted_suffix() {
        let mut picker = build_picker();
        picker.input.set_text("inv");
        picker.refresh_filter();

        let outcome = picker.autocomplete_selected();

        assert_eq!(outcome, TextInputEventOutcome::Handled);
        assert_eq!(picker.input.text(), "invoice");
        assert_eq!(picker.input.suggestion_suffix(), None);
    }
}
