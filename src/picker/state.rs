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
    pub aliases: Vec<String>,
    pub label: String,
    pub field_keys: Vec<String>,
    pub completion_key: Option<String>,
}

impl PickerScope {
    pub fn new<T: Into<String>, L: Into<String>>(
        token: T,
        label: L,
        field_keys: Vec<String>,
    ) -> Self {
        Self {
            token: token.into(),
            aliases: Vec::new(),
            label: label.into(),
            field_keys,
            completion_key: None,
        }
    }

    pub fn with_aliases<I, S>(mut self, aliases: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_completion_key<S: Into<String>>(mut self, key: S) -> Self {
        self.completion_key = Some(key.into());
        self
    }

    fn matches_token(&self, token: &str) -> bool {
        self.token == token || self.aliases.iter().any(|alias| alias == token)
    }

    fn searchable_values<'a>(&'a self, entry: &'a PickerEntry) -> Vec<&'a str> {
        let scoped: Vec<&str> = entry
            .fields
            .iter()
            .filter(|field| self.field_keys.iter().any(|key| key == &field.key))
            .map(|field| field.value.as_str())
            .collect();

        if scoped.is_empty() {
            vec![entry.label.as_str()]
        } else {
            scoped
        }
    }

    fn completion_value<'a>(&'a self, entry: &'a PickerEntry) -> Option<&'a str> {
        if let Some(key) = &self.completion_key {
            if key == "label" {
                return Some(entry.label.as_str());
            }

            if let Some(field) = entry.fields.iter().find(|field| &field.key == key) {
                return Some(field.value.as_str());
            }
        }

        for key in &self.field_keys {
            if key == "label" {
                return Some(entry.label.as_str());
            }

            if let Some(field) = entry.fields.iter().find(|field| &field.key == key) {
                return Some(field.value.as_str());
            }
        }

        Some(entry.label.as_str())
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
            .active_scope_label(self.input.cursor_position())
            .map(str::to_string)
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

    fn recompute_inline_suggestion(&mut self) {
        let query = self.input.text();
        let cursor = self.input.cursor_position();
        let parsed = ParsedQuery::parse(&query, &self.scopes);
        let suffix = self
            .selected_entry()
            .and_then(|entry| parsed.trailing_completion_suffix(&query, cursor, entry));

        if let Some(suffix) = suffix {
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

#[derive(Debug, Clone, Copy)]
struct QueryToken<'a> {
    text: &'a str,
    byte_start: usize,
    byte_end: usize,
    char_end: usize,
}

#[derive(Debug, Clone)]
enum QuerySegmentKind<'a> {
    Default,
    Scoped {
        scope: &'a PickerScope,
        scope_token_char_end: usize,
    },
}

#[derive(Debug, Clone)]
struct QuerySegment<'a> {
    kind: QuerySegmentKind<'a>,
    text: String,
    terms: Vec<String>,
}

#[derive(Debug, Clone)]
struct ParsedQuery<'a> {
    query_char_len: usize,
    ends_with_whitespace: bool,
    segments: Vec<QuerySegment<'a>>,
}

impl<'a> ParsedQuery<'a> {
    fn parse(query: &'a str, scopes: &'a [PickerScope]) -> Self {
        let tokens = tokenize_query(query);
        let mut segments = Vec::new();
        let mut default_tokens: Vec<QueryToken<'a>> = Vec::new();
        let mut pending_scope: Option<PendingScope<'a>> = None;
        let query_char_len = query.chars().count();

        for token in tokens {
            if let Some(scope_name) = token.text.strip_prefix('%') {
                if let Some(scope) = scopes.iter().find(|scope| scope.matches_token(scope_name)) {
                    if let Some(pending) = pending_scope.take() {
                        segments.push(pending.finish(query));
                    }
                    if !default_tokens.is_empty() {
                        segments.push(QuerySegment::from_default(query, &default_tokens));
                        default_tokens.clear();
                    }

                    pending_scope = Some(PendingScope::new(scope, token.char_end));
                    continue;
                }
            }

            if let Some(pending) = pending_scope.as_mut() {
                pending.push_value_token(token);
            } else {
                default_tokens.push(token);
            }
        }

        if let Some(pending) = pending_scope {
            segments.push(pending.finish(query));
        }

        if !default_tokens.is_empty() {
            segments.push(QuerySegment::from_default(query, &default_tokens));
        }

        Self {
            query_char_len,
            ends_with_whitespace: query.chars().last().is_some_and(char::is_whitespace),
            segments,
        }
    }

    fn active_scope_label(&self, cursor_chars: usize) -> Option<&'a str> {
        let QuerySegmentKind::Scoped { scope, .. } =
            self.trailing_active_segment(cursor_chars)?.kind
        else {
            return None;
        };

        Some(scope.label.as_str())
    }

    fn trailing_completion_suffix(
        &self,
        _query: &str,
        cursor_chars: usize,
        entry: &PickerEntry,
    ) -> Option<String> {
        let segment = self.trailing_active_segment(cursor_chars)?;
        let candidate = match &segment.kind {
            QuerySegmentKind::Default => entry.label.as_str(),
            QuerySegmentKind::Scoped { scope, .. } => scope.completion_value(entry)?,
        };

        let typed = segment.text.as_str();
        let candidate_lower = candidate.to_lowercase();
        let typed_lower = typed.to_lowercase();
        if !candidate_lower.starts_with(&typed_lower) || candidate.len() <= typed.len() {
            if typed.is_empty() {
                return match &segment.kind {
                    QuerySegmentKind::Scoped {
                        scope_token_char_end,
                        ..
                    } if *scope_token_char_end == self.query_char_len => {
                        Some(format!(" {}", candidate))
                    }
                    _ if candidate.is_empty() => None,
                    _ => Some(candidate.to_string()),
                };
            }

            return None;
        }

        let suffix = candidate[typed.len()..].to_string();
        if suffix.is_empty() {
            return None;
        }

        if typed.is_empty() {
            match &segment.kind {
                QuerySegmentKind::Scoped {
                    scope_token_char_end,
                    ..
                } if *scope_token_char_end == self.query_char_len => {
                    Some(format!(" {}", suffix))
                }
                _ => Some(suffix),
            }
        } else {
            Some(suffix)
        }
    }

    fn trailing_active_segment(&self, cursor_chars: usize) -> Option<&QuerySegment<'a>> {
        if cursor_chars != self.query_char_len || self.ends_with_whitespace {
            return None;
        }

        self.segments.last()
    }

    fn matches(&self, entry: &PickerEntry) -> bool {
        self.segments.iter().all(|segment| match &segment.kind {
            QuerySegmentKind::Default => {
                segment.terms.iter().all(|term| {
                    entry.fields.iter().any(|field| {
                        field.value.to_lowercase().contains(term)
                    })
                })
            }
            QuerySegmentKind::Scoped { scope, .. } => {
                let searchable_values = scope.searchable_values(entry);
                segment.terms.iter().all(|term| {
                    searchable_values
                        .iter()
                        .any(|value| value.to_lowercase().contains(term))
                })
            }
        })
    }
}

#[derive(Debug, Clone)]
struct PendingScope<'a> {
    scope: &'a PickerScope,
    scope_token_char_end: usize,
    value_tokens: Vec<QueryToken<'a>>,
}

impl<'a> PendingScope<'a> {
    fn new(scope: &'a PickerScope, scope_token_char_end: usize) -> Self {
        Self {
            scope,
            scope_token_char_end,
            value_tokens: Vec::new(),
        }
    }

    fn push_value_token(&mut self, token: QueryToken<'a>) {
        self.value_tokens.push(token);
    }

    fn finish(self, query: &str) -> QuerySegment<'a> {
        let text = if let (Some(first), Some(last)) =
            (self.value_tokens.first(), self.value_tokens.last())
        {
            query[first.byte_start..last.byte_end].trim().to_string()
        } else {
            String::new()
        };

        QuerySegment {
            kind: QuerySegmentKind::Scoped {
                scope: self.scope,
                scope_token_char_end: self.scope_token_char_end,
            },
            terms: split_terms(&text),
            text,
        }
    }
}

impl<'a> QuerySegment<'a> {
    fn from_default(query: &str, tokens: &[QueryToken<'a>]) -> Self {
        let first = tokens.first().expect("default segment needs tokens");
        let last = tokens.last().expect("default segment needs tokens");
        let text = query[first.byte_start..last.byte_end].trim().to_string();

        Self {
            kind: QuerySegmentKind::Default,
            terms: split_terms(&text),
            text,
        }
    }
}

fn split_terms(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|term| term.to_lowercase())
        .collect()
}

fn tokenize_query(query: &str) -> Vec<QueryToken<'_>> {
    let mut tokens = Vec::new();
    let mut token_byte_start = None;
    let mut char_pos = 0usize;

    for (byte_idx, ch) in query.char_indices() {
        if ch.is_whitespace() {
            if let Some(start) = token_byte_start.take() {
                tokens.push(QueryToken {
                    text: &query[start..byte_idx],
                    byte_start: start,
                    byte_end: byte_idx,
                    char_end: char_pos,
                });
            }
        } else if token_byte_start.is_none() {
            token_byte_start = Some(byte_idx);
        }

        char_pos += 1;
    }

    if let Some(start) = token_byte_start {
        tokens.push(QueryToken {
            text: &query[start..],
            byte_start: start,
            byte_end: query.len(),
            char_end: char_pos,
        });
    }

    tokens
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
            PickerScope::new("table", "Table", vec!["label".to_string()])
                .with_completion_key("label"),
            PickerScope::new("profile", "Profile", vec!["profile".to_string()])
                .with_completion_key("profile"),
            PickerScope::new("dependency", "Dependency", vec!["dependency".to_string()])
                .with_aliases(["dep"])
                .with_completion_key("dependency"),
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
        picker.input.set_text("%dependency department");
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
    }

    #[test]
    fn repeated_scoped_clauses_filter_with_and_logic() {
        let mut picker = build_picker();
        picker
            .input
            .set_text("invoice %profile finance %dependency customer");
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
    }

    #[test]
    fn scope_aliases_are_supported() {
        let mut picker = build_picker();
        picker.input.set_text("%dep customer");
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

    #[test]
    fn scoped_clause_exposes_trailing_suffix_for_active_scope() {
        let mut picker = build_picker();
        picker.input.set_text("%profile fin");
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), Some("ance"));
    }
}
