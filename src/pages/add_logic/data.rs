use crate::config::binds::config::EditorKeybindingMode;
use std::cell::RefCell;
use std::collections::HashMap;
use tui_pages::canvas::{
    DataProvider, SuggestionItem, SuggestionQuery, SuggestionTrigger, TextAreaDataProvider,
    TextAreaProvider,
};

#[derive(Clone, Debug)]
pub struct AddLogicState {
    pub profile_name: String,
    pub selected_table_id: Option<i64>,
    pub selected_table_name: Option<String>,
    pub target_column: String,
    pub logic_name_input: String,
    pub script_content: String,
    pub description_input: String,
    pub has_unsaved_changes: bool,
    pub editor_keybinding_mode: EditorKeybindingMode,
    pub linked_table_names: Vec<String>,
    pub available_table_names: Vec<String>,
    pub table_relationships: HashMap<String, Vec<String>>,
    pub table_columns_by_table: HashMap<String, Vec<String>>,
    pub table_column_types_by_table: HashMap<String, HashMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ScriptSuggestionKind {
    AggregateTable {
        operation: String,
    },
    AggregateColumn {
        operation: String,
        table_name: String,
    },
    Anchor {
        target_table: String,
    },
    RootReference,
    ColumnName {
        table_name: String,
        reference_prefix: String,
    },
}

#[derive(Debug)]
pub struct AddLogicScriptProvider {
    text: TextAreaProvider,
    current_table_name: Option<String>,
    linked_table_names: Vec<String>,
    available_table_names: Vec<String>,
    table_relationships: HashMap<String, Vec<String>>,
    table_columns_by_table: HashMap<String, Vec<String>>,
    table_column_types_by_table: HashMap<String, HashMap<String, String>>,
    awaiting_column_autocomplete: RefCell<Option<String>>,
}

impl AddLogicState {
    pub const INPUT_FIELD_COUNT: usize = 2;

    pub fn new() -> Self {
        Self {
            profile_name: "default".to_string(),
            selected_table_id: None,
            selected_table_name: None,
            target_column: String::new(),
            logic_name_input: String::new(),
            script_content: String::new(),
            description_input: String::new(),
            has_unsaved_changes: false,
            editor_keybinding_mode: EditorKeybindingMode::default(),
            linked_table_names: Vec::new(),
            available_table_names: Vec::new(),
            table_relationships: HashMap::new(),
            table_columns_by_table: HashMap::new(),
            table_column_types_by_table: HashMap::new(),
        }
    }

    pub fn set_table_columns(&mut self, table_name: &str, columns: Vec<String>) {
        self.table_columns_by_table
            .insert(table_name.to_string(), columns);
    }

    pub fn set_table_columns_with_types(
        &mut self,
        table_name: &str,
        columns: Vec<(String, String)>,
    ) {
        let mut column_names = Vec::with_capacity(columns.len());
        let mut column_types = HashMap::with_capacity(columns.len());

        for (name, data_type) in columns {
            column_types.insert(name.clone(), data_type);
            column_names.push(name);
        }

        self.table_columns_by_table
            .insert(table_name.to_string(), column_names);
        self.table_column_types_by_table
            .insert(table_name.to_string(), column_types);
    }

    pub fn column_type_for(&self, table_name: &str, column_name: &str) -> Option<&str> {
        self.table_column_types_by_table
            .get(table_name)
            .and_then(|columns| columns.get(column_name))
            .map(String::as_str)
    }

    pub fn set_linked_table_names(&mut self, table_names: Vec<String>) {
        self.linked_table_names = table_names;
    }

    pub fn set_available_table_names(&mut self, table_names: Vec<String>) {
        self.available_table_names = table_names;
    }

    pub fn set_table_relationships(&mut self, relationships: HashMap<String, Vec<String>>) {
        self.table_relationships = relationships;
    }
}

impl Default for AddLogicState {
    fn default() -> Self {
        Self::new()
    }
}

impl DataProvider for AddLogicState {
    fn field_count(&self) -> usize {
        Self::INPUT_FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        // Locale is fixed at startup, so the localized labels are computed once
        // and stored for the program lifetime (the trait requires `&str`).
        static LABELS: std::sync::OnceLock<[String; 2]> = std::sync::OnceLock::new();
        let labels = LABELS.get_or_init(|| {
            [
                crate::tr!("field-logic-name"),
                crate::tr!("field-description"),
            ]
        });
        labels.get(index).map(String::as_str).unwrap_or("")
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            0 => &self.logic_name_input,
            1 => &self.description_input,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            0 => self.logic_name_input = value,
            1 => self.description_input = value,
            _ => return,
        }

        self.has_unsaved_changes = true;
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        let _ = field_index;
        false
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        let _ = field_index;
        SuggestionTrigger::None
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        let _ = (field_index, query);
        Vec::new()
    }
}

impl AddLogicScriptProvider {
    pub fn from_text<S: Into<String>>(text: S) -> Self {
        Self {
            text: TextAreaProvider::from_text(text),
            current_table_name: None,
            linked_table_names: Vec::new(),
            available_table_names: Vec::new(),
            table_relationships: HashMap::new(),
            table_columns_by_table: HashMap::new(),
            table_column_types_by_table: HashMap::new(),
            awaiting_column_autocomplete: RefCell::new(None),
        }
    }

    pub fn sync_context(
        &mut self,
        current_table_name: Option<String>,
        linked_table_names: Vec<String>,
        available_table_names: Vec<String>,
        table_relationships: HashMap<String, Vec<String>>,
        table_columns_by_table: HashMap<String, Vec<String>>,
        table_column_types_by_table: HashMap<String, HashMap<String, String>>,
    ) {
        self.current_table_name = current_table_name;
        self.linked_table_names = linked_table_names;
        self.available_table_names = available_table_names;
        self.table_relationships = table_relationships;
        self.table_columns_by_table = table_columns_by_table;
        self.table_column_types_by_table = table_column_types_by_table;
    }

    pub fn awaiting_column_autocomplete(&self) -> Option<String> {
        self.awaiting_column_autocomplete.borrow().clone()
    }

    pub fn clear_awaiting_column_autocomplete(&self) {
        *self.awaiting_column_autocomplete.borrow_mut() = None;
    }

    fn char_to_byte_idx(text: &str, char_idx: usize) -> usize {
        text.char_indices()
            .nth(char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or(text.len())
    }

    fn token_replace_range(text: &str, cursor: usize) -> (usize, usize) {
        let chars = text.chars().collect::<Vec<_>>();
        let mut start = cursor.min(chars.len());
        let mut end = cursor.min(chars.len());

        while start > 0 && Self::is_reference_char(chars[start - 1]) {
            start -= 1;
        }

        while end < chars.len() && Self::is_reference_char(chars[end]) {
            end += 1;
        }

        (start, end)
    }

    fn is_reference_char(ch: char) -> bool {
        ch.is_alphanumeric() || ch == '_' || ch == '@' || ch == '.' || ch == '[' || ch == ']'
    }

    fn suggestion_matches(suggestion: &SuggestionItem, filter_text: &str) -> bool {
        if filter_text.is_empty() {
            return true;
        }

        let needle = filter_text.to_lowercase();
        suggestion.display_text.to_lowercase().contains(&needle)
            || suggestion.value_to_store.to_lowercase().contains(&needle)
    }

    fn detect_script_suggestion_kind(query: &str) -> Option<ScriptSuggestionKind> {
        if let Some(rest) = query.strip_prefix("aggregate-table:") {
            let (operation, _) = rest.split_once(':')?;
            return Some(ScriptSuggestionKind::AggregateTable {
                operation: operation.to_string(),
            });
        }
        if let Some(rest) = query.strip_prefix("aggregate-column:") {
            let mut parts = rest.splitn(3, ':');
            return Some(ScriptSuggestionKind::AggregateColumn {
                operation: parts.next()?.to_string(),
                table_name: parts.next()?.to_string(),
            });
        }
        if let Some(rest) = query.strip_prefix("via:") {
            let (target_table, _) = rest.split_once(':')?;
            return Some(ScriptSuggestionKind::Anchor {
                target_table: target_table.to_string(),
            });
        }
        if !query.starts_with('@') {
            return None;
        }

        if let Some(reference) = query.strip_prefix('@') {
            if let Some((raw_table_name, _column_prefix)) = reference.split_once('.') {
                let table_name = raw_table_name
                    .split_once('[')
                    .map(|(name, _)| name)
                    .unwrap_or(raw_table_name);
                if !table_name.is_empty() {
                    return Some(ScriptSuggestionKind::ColumnName {
                        table_name: table_name.to_string(),
                        reference_prefix: format!("@{}.", raw_table_name),
                    });
                }
            }
        }

        Some(ScriptSuggestionKind::RootReference)
    }

    fn build_root_reference_suggestions(&self, filter_text: &str) -> Vec<SuggestionItem> {
        let mut suggestions = Vec::new();

        for operation in ["add", "sub"] {
            let value = format!("@{}(", operation);
            suggestions.push(SuggestionItem::new(
                format!("Quantity ledger operation: {}", value),
                value,
            ));
        }

        for operation in [
            "sum",
            "min",
            "max",
            "count",
            "count_distinct",
            "count_rows",
            "exists",
            "any",
            "all",
        ] {
            let value = format!("@{}(", operation);
            suggestions.push(SuggestionItem::new(
                format!("Aggregate function: {}", value),
                value,
            ));
        }

        for linked_table in &self.linked_table_names {
            let prefix = format!("@{}.", linked_table);
            suggestions.push(SuggestionItem::new(
                format!("Linked table: {}", prefix),
                prefix,
            ));
        }

        if let Some(current_table) = self.current_table_name.as_deref() {
            if let Some(columns) = self.table_columns_by_table.get(current_table) {
                suggestions.extend(columns.iter().map(|column| {
                    let value = format!("@{}", column);
                    SuggestionItem::new(format!("Same table column: {}", value), value)
                }));
            }
        }

        suggestions
            .into_iter()
            .filter(|suggestion| Self::suggestion_matches(suggestion, filter_text))
            .collect()
    }

    fn build_aggregate_table_suggestions(
        &self,
        operation: &str,
        filter_text: &str,
    ) -> Vec<SuggestionItem> {
        let row_operation = matches!(operation, "count_rows" | "exists");
        self.available_table_names
            .iter()
            .map(|table| {
                let value = if row_operation {
                    format!("{} via ", table)
                } else {
                    format!("{}.", table)
                };
                SuggestionItem::new(format!("Aggregate table: {}", table), value)
            })
            .filter(|suggestion| Self::suggestion_matches(suggestion, filter_text))
            .collect()
    }

    fn aggregate_accepts_type(operation: &str, data_type: &str) -> bool {
        let normalized = data_type.to_ascii_lowercase();
        match operation {
            "sum" | "min" | "max" => {
                normalized == "int"
                    || normalized == "integer"
                    || normalized == "money"
                    || normalized.starts_with("decimal")
                    || normalized.starts_with("numeric")
            }
            "any" | "all" => normalized == "bool" || normalized == "boolean",
            "count" | "count_distinct" => true,
            _ => false,
        }
    }

    fn build_aggregate_column_suggestions(
        &self,
        operation: &str,
        table_name: &str,
        filter_text: &str,
    ) -> Vec<SuggestionItem> {
        let Some(columns) = self.table_columns_by_table.get(table_name) else {
            *self.awaiting_column_autocomplete.borrow_mut() = Some(table_name.to_string());
            return Vec::new();
        };
        self.clear_awaiting_column_autocomplete();
        columns
            .iter()
            .filter(|column| {
                self.table_column_types_by_table
                    .get(table_name)
                    .and_then(|types| types.get(*column))
                    .is_some_and(|data_type| Self::aggregate_accepts_type(operation, data_type))
            })
            .map(|column| {
                SuggestionItem::new(
                    format!("Aggregate column: {}.{}", table_name, column),
                    format!("{} via ", column),
                )
            })
            .filter(|suggestion| Self::suggestion_matches(suggestion, filter_text))
            .collect()
    }

    fn graph(&self) -> HashMap<String, Vec<String>> {
        let mut graph = HashMap::<String, Vec<String>>::new();
        for (source, targets) in &self.table_relationships {
            graph.entry(source.clone()).or_default();
            for target in targets {
                if !graph.entry(source.clone()).or_default().contains(target) {
                    graph
                        .entry(source.clone())
                        .or_default()
                        .push(target.clone());
                }
                if !graph.entry(target.clone()).or_default().contains(source) {
                    graph
                        .entry(target.clone())
                        .or_default()
                        .push(source.clone());
                }
            }
        }
        graph
    }

    fn shortest_path_stats(
        graph: &HashMap<String, Vec<String>>,
        start: &str,
        end: &str,
    ) -> Option<(usize, usize)> {
        if start == end {
            return Some((0, 1));
        }
        let mut queue = std::collections::VecDeque::from([start.to_string()]);
        let mut distance = HashMap::from([(start.to_string(), 0usize)]);
        let mut paths = HashMap::from([(start.to_string(), 1usize)]);
        while let Some(table) = queue.pop_front() {
            let current_distance = distance[&table];
            for next in graph.get(&table).into_iter().flatten() {
                match distance.get(next).copied() {
                    None => {
                        distance.insert(next.clone(), current_distance + 1);
                        paths.insert(next.clone(), paths[&table]);
                        queue.push_back(next.clone());
                    }
                    Some(known) if known == current_distance + 1 => {
                        let count = paths[next].saturating_add(paths[&table]).min(2);
                        paths.insert(next.clone(), count);
                    }
                    _ => {}
                }
            }
        }
        Some((*distance.get(end)?, *paths.get(end)?))
    }

    fn build_anchor_suggestions(
        &self,
        target_table: &str,
        filter_text: &str,
    ) -> Vec<SuggestionItem> {
        let Some(source_table) = self.current_table_name.as_deref() else {
            return Vec::new();
        };
        let graph = self.graph();
        let mut candidates = self.available_table_names.clone();
        if !candidates.iter().any(|table| table == source_table) {
            candidates.push(source_table.to_string());
        }
        let mut ranked = candidates
            .into_iter()
            .filter_map(|anchor| {
                let (source_distance, source_paths) =
                    Self::shortest_path_stats(&graph, source_table, &anchor)?;
                let (target_distance, target_paths) =
                    Self::shortest_path_stats(&graph, &anchor, target_table)?;
                if source_paths != 1 || target_paths != 1 {
                    return None;
                }
                let degree = graph.get(&anchor).map_or(0, Vec::len);
                Some((
                    source_distance + target_distance,
                    std::cmp::Reverse(degree),
                    anchor,
                ))
            })
            .collect::<Vec<_>>();
        ranked.sort();
        ranked
            .into_iter()
            .map(|(distance, std::cmp::Reverse(degree), anchor)| {
                SuggestionItem::new(
                    format!(
                        "Path anchor: {} (route {}, connections {})",
                        anchor, distance, degree
                    ),
                    format!("{})", anchor),
                )
            })
            .filter(|suggestion| Self::suggestion_matches(suggestion, filter_text))
            .collect()
    }

    fn build_column_name_suggestions(
        &self,
        table_name: &str,
        reference_prefix: &str,
        filter_text: &str,
    ) -> Vec<SuggestionItem> {
        let Some(columns) = self.table_columns_by_table.get(table_name) else {
            *self.awaiting_column_autocomplete.borrow_mut() = Some(table_name.to_string());
            return Vec::new();
        };

        self.clear_awaiting_column_autocomplete();

        columns
            .iter()
            .map(|column| {
                let base = format!("{}{}", reference_prefix, column);
                SuggestionItem::new(format!("Reference: {}", base), base)
            })
            .filter(|suggestion| Self::suggestion_matches(suggestion, filter_text))
            .collect()
    }
}

impl DataProvider for AddLogicScriptProvider {
    fn field_count(&self) -> usize {
        self.text.field_count()
    }

    fn field_name(&self, index: usize) -> &str {
        self.text.field_name(index)
    }

    fn field_value(&self, index: usize) -> &str {
        self.text.field_value(index)
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        self.text.set_field_value(index, value);
    }

    fn supports_suggestions(&self, _field_index: usize) -> bool {
        true
    }

    fn suggestion_trigger(&self, _field_index: usize) -> SuggestionTrigger {
        SuggestionTrigger::WhenFieldStarts
    }

    fn suggestion_query(&self, field_index: usize, cursor_char: usize) -> Option<SuggestionQuery> {
        let line = self.field_value(field_index);
        let cursor_byte = Self::char_to_byte_idx(line, cursor_char);
        let before_cursor = &line[..cursor_byte];
        if let Some(aggregate_byte) = before_cursor.rfind('@') {
            let aggregate = &before_cursor[aggregate_byte + 1..];
            if let Some((operation, argument)) = aggregate.split_once('(') {
                let supported = matches!(
                    operation,
                    "sum"
                        | "min"
                        | "max"
                        | "count"
                        | "count_distinct"
                        | "count_rows"
                        | "exists"
                        | "any"
                        | "all"
                );
                if supported && !argument.contains(')') {
                    let argument_byte = aggregate_byte + 1 + operation.len() + 1;
                    let argument_start = line[..argument_byte].chars().count();
                    if let Some((reference, anchor_filter)) = argument.split_once(" via ") {
                        let target_table =
                            reference.split_once('.').map_or(reference, |pair| pair.0);
                        let anchor_byte = argument_byte + reference.len() + " via ".len();
                        let anchor_start = line[..anchor_byte].chars().count();
                        let mut replace_end = cursor_char;
                        if line[cursor_byte..].starts_with(')') {
                            replace_end += 1;
                        }
                        return Some(SuggestionQuery::with_replace_range(
                            format!("via:{}:{}", target_table, anchor_filter),
                            (anchor_start, replace_end),
                        ));
                    }
                    if matches!(operation, "count_rows" | "exists") {
                        return Some(SuggestionQuery::with_replace_range(
                            format!("aggregate-table:{}:{}", operation, argument),
                            (argument_start, cursor_char),
                        ));
                    }
                    if let Some((table_name, column_filter)) = argument.split_once('.') {
                        let column_byte = argument_byte + table_name.len() + 1;
                        let column_start = line[..column_byte].chars().count();
                        return Some(SuggestionQuery::with_replace_range(
                            format!(
                                "aggregate-column:{}:{}:{}",
                                operation, table_name, column_filter
                            ),
                            (column_start, cursor_char),
                        ));
                    }
                    return Some(SuggestionQuery::with_replace_range(
                        format!("aggregate-table:{}:{}", operation, argument),
                        (argument_start, cursor_char),
                    ));
                }
            }
        }
        let replace_range = Self::token_replace_range(line, cursor_char);
        let start_byte = Self::char_to_byte_idx(line, replace_range.0);
        let end_byte = Self::char_to_byte_idx(line, replace_range.1);
        let query = line[start_byte..end_byte].to_string();

        if query.starts_with('@') {
            Some(SuggestionQuery::with_replace_range(query, replace_range))
        } else {
            None
        }
    }

    fn fetch_suggestions_sync(&self, _field_index: usize, query: &str) -> Vec<SuggestionItem> {
        self.clear_awaiting_column_autocomplete();

        match Self::detect_script_suggestion_kind(query) {
            Some(ScriptSuggestionKind::AggregateTable { operation }) => {
                let filter = query.rsplit_once(':').map_or("", |pair| pair.1);
                self.build_aggregate_table_suggestions(&operation, filter)
            }
            Some(ScriptSuggestionKind::AggregateColumn {
                operation,
                table_name,
            }) => {
                let filter = query.rsplit_once(':').map_or("", |pair| pair.1);
                self.build_aggregate_column_suggestions(&operation, &table_name, filter)
            }
            Some(ScriptSuggestionKind::Anchor { target_table }) => {
                let filter = query.rsplit_once(':').map_or("", |pair| pair.1);
                self.build_anchor_suggestions(&target_table, filter)
            }
            Some(ScriptSuggestionKind::RootReference) => {
                self.build_root_reference_suggestions(query)
            }
            Some(ScriptSuggestionKind::ColumnName {
                table_name,
                reference_prefix,
            }) => self.build_column_name_suggestions(&table_name, &reference_prefix, query),
            None => Vec::new(),
        }
    }

    fn accept_suggestion(
        &mut self,
        field_index: usize,
        _cursor_char: usize,
        suggestion: &SuggestionItem,
        query: &SuggestionQuery,
    ) -> usize {
        let line = self.field_value(field_index).to_string();

        let Some((replace_start, replace_end)) = query.replace_range else {
            let value = suggestion.value_to_store.clone();
            let cursor = value.chars().count();
            self.set_field_value(field_index, value);
            return cursor;
        };

        let start_byte = Self::char_to_byte_idx(&line, replace_start);
        let end_byte = Self::char_to_byte_idx(&line, replace_end);

        let mut updated_line = String::new();
        updated_line.push_str(&line[..start_byte]);
        updated_line.push_str(&suggestion.value_to_store);
        updated_line.push_str(&line[end_byte..]);
        self.set_field_value(field_index, updated_line);

        replace_start + suggestion.value_to_store.chars().count()
    }
}

impl TextAreaDataProvider for AddLogicScriptProvider {
    fn from_text(text: String) -> Self
    where
        Self: Sized,
    {
        AddLogicScriptProvider::from_text(text)
    }

    fn to_text(&self) -> String {
        self.text.to_text()
    }

    fn set_text(&mut self, text: String) {
        self.text.set_text(text);
    }

    fn line_count(&self) -> usize {
        self.text.line_count()
    }

    fn split_line_at(&mut self, line_idx: usize, at_char: usize) -> usize {
        self.text.split_line_at(line_idx, at_char)
    }

    fn join_with_next(&mut self, line_idx: usize) -> Option<usize> {
        self.text.join_with_next(line_idx)
    }

    fn join_with_prev(&mut self, line_idx: usize) -> Option<(usize, usize)> {
        self.text.join_with_prev(line_idx)
    }

    fn insert_blank_line_after(&mut self, line_idx: usize) -> usize {
        self.text.insert_blank_line_after(line_idx)
    }

    fn insert_blank_line_before(&mut self, line_idx: usize) -> usize {
        self.text.insert_blank_line_before(line_idx)
    }
}
