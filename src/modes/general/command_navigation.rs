// src/modes/general/command_navigation.rs
use common::proto::komp_ac::table_definition::ProfileTreeResponse;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::{HashMap, HashSet};
use tui_pages::canvas::{TextInputEventOutcome, TextInputState};

#[derive(Debug, Clone, PartialEq)]
pub enum NavigationType {
    FindFile,
    TableTree,
}

#[derive(Debug, Clone)]
pub struct TableDependencyGraph {
    all_tables: HashSet<String>,
    dependents_map: HashMap<String, Vec<String>>,
    root_tables: Vec<String>,
}

impl TableDependencyGraph {
    pub fn from_profile_tree(profile_tree: &ProfileTreeResponse) -> Self {
        let mut dependents_map: HashMap<String, Vec<String>> = HashMap::new();
        let mut all_tables_set: HashSet<String> = HashSet::new();
        let mut table_dependencies: HashMap<String, Vec<String>> = HashMap::new();

        for profile in &profile_tree.profiles {
            for table in &profile.tables {
                all_tables_set.insert(table.name.clone());
                let dependency_tables = table
                    .depends_on
                    .iter()
                    .map(|dependency| dependency.table_name.clone())
                    .collect::<Vec<_>>();
                table_dependencies.insert(table.name.clone(), dependency_tables.clone());

                for dependency_name in dependency_tables {
                    dependents_map
                        .entry(dependency_name)
                        .or_default()
                        .push(table.name.clone());
                }
            }
        }

        let root_tables: Vec<String> = all_tables_set
            .iter()
            .filter(|name| {
                table_dependencies
                    .get(*name)
                    .is_none_or(|deps| deps.iter().all(|dep| !all_tables_set.contains(dep)))
            })
            .cloned()
            .collect();

        let mut sorted_root_tables = root_tables;
        sorted_root_tables.sort();

        if sorted_root_tables.is_empty() {
            sorted_root_tables = all_tables_set.iter().cloned().collect();
            sorted_root_tables.sort();
        }

        for dependents_list in dependents_map.values_mut() {
            dependents_list.sort();
            dependents_list.dedup();
        }

        Self {
            all_tables: all_tables_set,
            dependents_map,
            root_tables: sorted_root_tables,
        }
    }

    pub fn get_dependent_children(&self, path: &str) -> Vec<String> {
        if path.is_empty() {
            return self.root_tables.clone();
        }

        let path_segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if let Some(last_segment_name) = path_segments.last() {
            if self.all_tables.contains(*last_segment_name) {
                return self
                    .dependents_map
                    .get(*last_segment_name)
                    .cloned()
                    .unwrap_or_default();
            }
        }
        Vec::new()
    }

    pub fn get_reachable_paths(&self, current_path: &str) -> Vec<String> {
        let mut out = Vec::new();

        if current_path.is_empty() {
            for root in &self.root_tables {
                let mut stack = HashSet::new();
                self.collect_reachable_paths(root, root.clone(), &mut stack, &mut out);
            }
        } else {
            for child in self.get_dependent_children(current_path) {
                let full_path = format!("{}/{}", current_path, child);
                let mut stack = current_path
                    .split('/')
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .collect::<HashSet<_>>();
                self.collect_reachable_paths(&child, full_path, &mut stack, &mut out);
            }
        }

        out.sort();
        out.dedup();
        out
    }

    fn collect_reachable_paths(
        &self,
        table: &str,
        full_path: String,
        stack: &mut HashSet<String>,
        out: &mut Vec<String>,
    ) {
        out.push(full_path.clone());

        if !stack.insert(table.to_string()) {
            return;
        }

        let children = self.dependents_map.get(table).cloned().unwrap_or_default();

        for child in children {
            self.collect_reachable_paths(&child, format!("{}/{}", full_path, child), stack, out);
        }

        stack.remove(table);
    }
}

pub struct NavigationState {
    pub active: bool,
    pub input: TextInputState,
    pub selected_index: Option<usize>,
    pub filtered_options: Vec<(usize, String)>,
    pub navigation_type: NavigationType,
    pub current_path: String,
    pub graph: Option<TableDependencyGraph>,
    pub all_options: Vec<String>,
}

impl NavigationState {
    pub fn new() -> Self {
        Self {
            active: false,
            input: TextInputState::default(),
            selected_index: None,
            filtered_options: Vec::new(),
            navigation_type: NavigationType::FindFile,
            current_path: String::new(),
            graph: None,
            all_options: Vec::new(),
        }
    }

    pub fn activate_find_file(&mut self, options: Vec<String>) {
        self.active = true;
        self.navigation_type = NavigationType::FindFile;
        self.all_options = options;
        self.set_input_text("");
        self.current_path.clear();
        self.graph = None;
        self.update_filtered_options();
    }

    pub fn activate_table_tree(&mut self, graph: TableDependencyGraph) {
        self.active = true;
        self.navigation_type = NavigationType::TableTree;
        self.graph = Some(graph);
        self.set_input_text("");
        self.current_path.clear();
        self.update_options_for_path();
    }

    pub fn deactivate(&mut self) {
        self.active = false;
        self.set_input_text("");
        self.all_options.clear();
        self.filtered_options.clear();
        self.selected_index = None;
        self.current_path.clear();
        self.graph = None;
    }

    pub fn add_char(&mut self, c: char) {
        match self.navigation_type {
            NavigationType::FindFile => {
                let mut text = self.input_text().to_string();
                text.push(c);
                self.set_input_text(text);
                self.update_filtered_options();
            }
            NavigationType::TableTree => {
                if c == '/' {
                    if !self.input_text().is_empty() {
                        let segment = self.input_text().to_string();
                        if self.current_path.is_empty() {
                            self.current_path = segment;
                        } else {
                            self.current_path.push('/');
                            self.current_path.push_str(&segment);
                        }
                        self.set_input_text("");
                        self.update_options_for_path();
                    }
                } else {
                    let mut text = self.input_text().to_string();
                    text.push(c);
                    self.set_input_text(text);
                    self.update_filtered_options();
                }
            }
        }
    }

    pub fn remove_char(&mut self) {
        match self.navigation_type {
            NavigationType::FindFile => {
                let mut text = self.input_text().to_string();
                text.pop();
                self.set_input_text(text);
                self.update_filtered_options();
            }
            NavigationType::TableTree => {
                let mut display = self.get_display_input();
                if display.pop().is_none() {
                    return;
                }
                self.set_table_tree_from_display(&display);
            }
        }
    }

    pub fn move_up(&mut self) {
        if self.filtered_options.is_empty() {
            self.selected_index = None;
            self.sync_autocomplete_suffix();
            return;
        }
        self.selected_index = match self.selected_index {
            Some(0) => Some(self.filtered_options.len() - 1),
            Some(current) => Some(current - 1),
            None => Some(self.filtered_options.len() - 1),
        };
        self.sync_autocomplete_suffix();
    }

    pub fn move_down(&mut self) {
        if self.filtered_options.is_empty() {
            self.selected_index = None;
            self.sync_autocomplete_suffix();
            return;
        }
        self.selected_index = match self.selected_index {
            Some(current) if current >= self.filtered_options.len() - 1 => Some(0),
            Some(current) => Some(current + 1),
            None => Some(0),
        };
        self.sync_autocomplete_suffix();
    }

    pub fn get_selected_option_str(&self) -> Option<&str> {
        self.selected_index
            .and_then(|idx| self.filtered_options.get(idx))
            .map(|(_, option_str)| option_str.as_str())
    }

    pub fn autocomplete_selected(&mut self) {
        match self.navigation_type {
            NavigationType::FindFile => {
                let outcome = self.input.accept_suggestion_suffix();
                if matches!(outcome, TextInputEventOutcome::Handled) {
                    self.update_filtered_options();
                }
            }
            NavigationType::TableTree => {
                let Some(selected_path) = self.get_selected_option_str().map(str::to_string) else {
                    return;
                };

                let relative = if self.current_path.is_empty() {
                    selected_path.as_str()
                } else if let Some(relative) =
                    selected_path.strip_prefix(&(self.current_path.clone() + "/"))
                {
                    relative
                } else {
                    selected_path.as_str()
                };

                let next_segment = relative.split('/').next().unwrap_or(relative);

                if !self.input_text().eq_ignore_ascii_case(next_segment) {
                    self.set_input_text(next_segment.to_string());
                    self.update_filtered_options();
                    return;
                }

                let next_path = if self.current_path.is_empty() {
                    next_segment.to_string()
                } else {
                    format!("{}/{}", self.current_path, next_segment)
                };

                let has_children = self
                    .graph
                    .as_ref()
                    .map(|graph| !graph.get_dependent_children(&next_path).is_empty())
                    .unwrap_or(false);

                if has_children {
                    self.current_path = next_path;
                    self.set_input_text("");
                    self.update_options_for_path();
                }
            }
        }
    }

    pub fn get_autocomplete_suffix(&self) -> Option<String> {
        let selected = self.get_selected_option_str()?;
        match self.navigation_type {
            NavigationType::FindFile => {
                if self.input_text().is_empty() {
                    return Some(selected.to_string());
                }

                let selected_lower = selected.to_lowercase();
                let input = self.input_text();
                let input_lower = input.to_lowercase();
                if !selected_lower.starts_with(&input_lower) || selected.len() <= input.len() {
                    return None;
                }

                Some(selected[input.len()..].to_string())
            }
            NavigationType::TableTree => {
                let display_input = self.get_display_input();
                let suggestion = if selected == display_input {
                    let descendant = self
                        .graph
                        .as_ref()
                        .and_then(|graph| graph.get_reachable_paths(selected).into_iter().next());
                    descendant.unwrap_or_else(|| selected.to_string())
                } else {
                    selected.to_string()
                };

                if display_input.is_empty() {
                    return Some(suggestion);
                }

                let selected_lower = suggestion.to_lowercase();
                let input_lower = display_input.to_lowercase();
                if !selected_lower.starts_with(&input_lower)
                    || suggestion.len() <= display_input.len()
                {
                    return None;
                }

                Some(suggestion[display_input.len()..].to_string())
            }
        }
    }

    pub fn get_display_input(&self) -> String {
        match self.navigation_type {
            NavigationType::FindFile => self.input_text().to_string(),
            NavigationType::TableTree => {
                if self.current_path.is_empty() {
                    self.input_text().to_string()
                } else if self.input_text().is_empty() {
                    format!("{}/", self.current_path)
                } else {
                    format!("{}/{}", self.current_path, self.input_text())
                }
            }
        }
    }

    pub fn get_display_option(&self, option: &str) -> String {
        match self.navigation_type {
            NavigationType::FindFile => option.to_string(),
            NavigationType::TableTree => option.to_string(),
        }
    }

    pub fn get_selected_value(&self) -> Option<String> {
        match self.navigation_type {
            NavigationType::FindFile => self.get_selected_option_str().map(|s| s.to_string()),
            NavigationType::TableTree => self.get_selected_option_str().map(|s| s.to_string()),
        }
    }

    fn update_options_for_path(&mut self) {
        if let NavigationType::TableTree = self.navigation_type {
            if let Some(graph) = &self.graph {
                self.all_options = graph.get_reachable_paths(&self.current_path);
            } else {
                self.all_options.clear();
            }
        }
        self.update_filtered_options();
    }

    fn update_filtered_options(&mut self) {
        let filter_text = match self.navigation_type {
            NavigationType::FindFile => self.input_text(),
            NavigationType::TableTree => "",
        }
        .to_lowercase();

        if matches!(self.navigation_type, NavigationType::TableTree) {
            let display_filter = self.get_display_input().to_lowercase();
            if display_filter.is_empty() {
                self.filtered_options = self
                    .all_options
                    .iter()
                    .enumerate()
                    .map(|(i, opt)| (i, opt.clone()))
                    .collect();
            } else {
                self.filtered_options = self
                    .all_options
                    .iter()
                    .enumerate()
                    .filter(|(_, opt)| opt.to_lowercase().starts_with(&display_filter))
                    .map(|(i, opt)| (i, opt.clone()))
                    .collect();
            }
        } else if filter_text.is_empty() {
            self.filtered_options = self
                .all_options
                .iter()
                .enumerate()
                .map(|(i, opt)| (i, opt.clone()))
                .collect();
        } else {
            self.filtered_options = self
                .all_options
                .iter()
                .enumerate()
                .filter(|(_, opt)| opt.to_lowercase().contains(&filter_text))
                .map(|(i, opt)| (i, opt.clone()))
                .collect();
        }

        if self.filtered_options.is_empty() {
            self.selected_index = None;
        } else {
            self.selected_index = Some(0);
        }
        self.sync_autocomplete_suffix();
    }

    fn set_table_tree_from_display(&mut self, display: &str) {
        if display.is_empty() {
            self.current_path.clear();
            self.set_input_text("");
            self.update_options_for_path();
            return;
        }

        if let Some(path) = display.strip_suffix('/') {
            self.current_path = path.to_string();
            self.set_input_text("");
        } else if let Some((path, input)) = display.rsplit_once('/') {
            self.current_path = path.to_string();
            self.set_input_text(input.to_string());
        } else {
            self.current_path.clear();
            self.set_input_text(display.to_string());
        }

        self.update_options_for_path();
        self.update_filtered_options();
    }

    /// Handle character input
    pub fn type_char(&mut self, c: char) {
        self.add_char(c);
    }

    /// Handle backspace
    pub fn backspace(&mut self) {
        self.remove_char();
    }

    /// Get currently selected path (if any)
    pub fn get_selected_path(&self) -> Option<String> {
        self.get_selected_value()
    }

    /// Select next item
    pub fn select_next(&mut self) {
        if self.filtered_options.is_empty() {
            self.selected_index = None;
            self.sync_autocomplete_suffix();
            return;
        }

        self.selected_index = Some(match self.selected_index {
            Some(idx) => (idx + 1) % self.filtered_options.len(),
            None => 0,
        });
        self.sync_autocomplete_suffix();
    }

    /// Select previous item
    pub fn select_previous(&mut self) {
        if self.filtered_options.is_empty() {
            self.selected_index = None;
            self.sync_autocomplete_suffix();
            return;
        }

        self.selected_index = Some(match self.selected_index {
            Some(0) => self.filtered_options.len() - 1,
            Some(idx) => idx - 1,
            None => self.filtered_options.len() - 1,
        });
        self.sync_autocomplete_suffix();
    }

    pub fn input(&self) -> &TextInputState {
        &self.input
    }

    pub fn input_mut(&mut self) -> &mut TextInputState {
        &mut self.input
    }

    pub fn handle_input_key(&mut self, key: KeyEvent) -> TextInputEventOutcome {
        if matches!(self.navigation_type, NavigationType::TableTree)
            && matches!(key.code, KeyCode::Char('/'))
            && key.modifiers == KeyModifiers::empty()
        {
            if !self.input_text().is_empty() {
                let segment = self.input_text().to_string();
                if self.current_path.is_empty() {
                    self.current_path = segment;
                } else {
                    self.current_path.push('/');
                    self.current_path.push_str(&segment);
                }
                self.set_input_text("");
                self.update_options_for_path();
            }
            return TextInputEventOutcome::Handled;
        }

        let before = self.input_text().to_string();
        let outcome = self.input.input(key);
        if before != self.input_text() {
            self.update_filtered_options();
        }
        outcome
    }

    pub fn paste(&mut self, text: &str) -> TextInputEventOutcome {
        if matches!(self.navigation_type, NavigationType::TableTree) {
            let filtered: String = text
                .chars()
                .filter(|&ch| ch != '\n' && ch != '\r')
                .collect();

            if filtered.is_empty() {
                return TextInputEventOutcome::Ignored;
            }

            let combined = format!("{}{}", self.get_display_input(), filtered);
            self.set_table_tree_from_display(&combined);
            return TextInputEventOutcome::Handled;
        }

        let before = self.input_text().to_string();
        let outcome = self.input.paste(text);
        if before != self.input_text() {
            self.update_filtered_options();
        }
        outcome
    }

    pub fn path_prefix(&self) -> String {
        if matches!(self.navigation_type, NavigationType::TableTree)
            && !self.current_path.is_empty()
        {
            format!("{}/", self.current_path)
        } else {
            String::new()
        }
    }

    fn input_text(&self) -> &str {
        self.input.current_text()
    }

    fn set_input_text<S: Into<String>>(&mut self, text: S) {
        self.input.set_text(text.into());
        self.input.enter_edit_mode();
    }

    fn sync_autocomplete_suffix(&mut self) {
        if let Some(suffix) = self.get_autocomplete_suffix() {
            self.input.set_suggestion_suffix(suffix);
        } else {
            self.input.clear_suggestion_suffix();
        }
    }
}

impl Default for NavigationState {
    fn default() -> Self {
        Self::new()
    }
}
