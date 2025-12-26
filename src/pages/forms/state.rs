// src/pages/forms/state.rs

use canvas::{DataProvider, AppMode};
#[cfg(feature = "validation")]
use canvas::{CharacterLimits, ValidationConfig, ValidationConfigBuilder};
#[cfg(feature = "validation")]
use canvas::validation::limits::CountMode;
use common::proto::komp_ac::search::search_response::Hit;
use crate::focus_manager::{Focusable, FocusTarget};
use std::collections::HashMap;

fn json_value_to_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

#[derive(Debug, Clone)]
pub struct FieldDefinition {
    pub display_name: String,
    pub data_key: String,
    pub is_link: bool,
    pub link_target_table: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FormState {
    pub id: i64,
    pub profile_name: String,
    pub table_name: String,
    pub total_count: u64,
    pub current_position: u64,
    pub fields: Vec<FieldDefinition>,
    pub values: Vec<String>,
    pub current_field: usize,
    pub has_unsaved_changes: bool,
    pub current_cursor_pos: usize,
    pub autocomplete_active: bool,
    pub autocomplete_suggestions: Vec<Hit>,
    pub selected_suggestion_index: Option<usize>,
    pub autocomplete_loading: bool,
    pub link_display_map: HashMap<usize, String>,
    pub app_mode: AppMode,
    // Validation 1 (character limits) per field. None = no validation for that field.
    // Leave room for future rules (patterns, masks, etc.).
    pub char_limits: Vec<Option<CharLimitsRule>>,
}

#[cfg(feature = "validation")]
#[derive(Debug, Clone)]
pub struct CharLimitsRule {
    pub min: Option<usize>,
    pub max: Option<usize>,
    pub warn_at: Option<usize>,
    pub count_mode: CountMode,
}

impl FormState {
    // Add this method
    pub fn deactivate_autocomplete(&mut self) {
        self.autocomplete_active = false;
        self.autocomplete_suggestions.clear();
        self.selected_suggestion_index = None;
        self.autocomplete_loading = false;
    }

    pub fn new(
        profile_name: String,
        table_name: String,
        fields: Vec<FieldDefinition>,
    ) -> Self {
        let values = vec![String::new(); fields.len()];
        let len = values.len();
        FormState {
            id: 0,
            profile_name,
            table_name,
            total_count: 0,
            current_position: 1,
            fields,
            values,
            current_field: 0,
            has_unsaved_changes: false,
            current_cursor_pos: 0,
            autocomplete_active: false,
            autocomplete_suggestions: Vec::new(),
            selected_suggestion_index: None,
            autocomplete_loading: false,
            link_display_map: HashMap::new(),
            app_mode: canvas::AppMode::Edit,
            char_limits: vec![None; len],
        }
    }

    pub fn get_display_name_for_hit(&self, hit: &Hit) -> String {
        if let Ok(content_map) =
            serde_json::from_str::<HashMap<String, serde_json::Value>>(
                &hit.content_json,
            )
        {
            const IGNORED_KEYS: &[&str] = &["id", "deleted", "created_at"];
            let mut keys: Vec<_> = content_map
                .keys()
                .filter(|k| !IGNORED_KEYS.contains(&k.as_str()))
                .cloned()
                .collect();
            keys.sort();

            let values: Vec<_> = keys
                .iter()
                .map(|key| {
                    content_map
                        .get(key)
                        .map(json_value_to_string)
                        .unwrap_or_default()
                })
                .filter(|s| !s.is_empty())
                .take(1)
                .collect();

            let display_part = values.first().cloned().unwrap_or_default();
            if display_part.is_empty() {
                format!("ID: {}", hit.id)
            } else {
                format!("{} | ID: {}", display_part, hit.id)
            }
        } else {
            format!("ID: {} (parse error)", hit.id)
        }
    }

    pub fn reset_to_empty(&mut self) {
        self.id = 0;
        self.values.iter_mut().for_each(|v| v.clear());
        self.current_field = 0;
        self.current_cursor_pos = 0;
        self.has_unsaved_changes = false;
        if self.total_count > 0 {
            self.current_position = self.total_count + 1;
        } else {
            self.current_position = 1;
        }
        self.deactivate_autocomplete();
        self.link_display_map.clear();
    }

    pub fn get_current_input(&self) -> &str {
        self.values
            .get(self.current_field)
            .map(|s| s.as_str())
            .unwrap_or("")
    }

    pub fn get_current_input_mut(&mut self) -> &mut String {
        self.link_display_map.remove(&self.current_field);
        self.values
            .get_mut(self.current_field)
            .expect("Invalid current_field index")
    }

    pub fn update_from_response(
        &mut self,
        response_data: &HashMap<String, String>,
        new_position: u64,
    ) {
        self.values = self
            .fields
            .iter()
            .map(|field_def| {
                response_data
                    .get(&field_def.data_key)
                    .cloned()
                    .unwrap_or_default()
            })
            .collect();

        let id_str_opt = response_data
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("id"))
            .map(|(_, v)| v);

        if let Some(id_str) = id_str_opt {
            if let Ok(parsed_id) = id_str.parse::<i64>() {
                self.id = parsed_id;
            } else {
                tracing::error!(
                    "Failed to parse 'id' field '{}' for table {}.{}",
                    id_str,
                    self.profile_name,
                    self.table_name
                );
                self.id = 0;
            }
        } else {
            self.id = 0;
        }

        self.current_position = new_position;
        self.has_unsaved_changes = false;
        self.current_field = 0;
        self.current_cursor_pos = 0;
        self.deactivate_autocomplete();
        self.link_display_map.clear();
    }

    // NEW: Keep the rich suggestions methods for compatibility
    pub fn get_rich_suggestions(&self) -> Option<&[Hit]> {
        if self.autocomplete_active {
            Some(&self.autocomplete_suggestions)
        } else {
            None
        }
    }

    pub fn activate_rich_suggestions(&mut self, suggestions: Vec<Hit>) {
        self.autocomplete_suggestions = suggestions;
        self.autocomplete_active = !self.autocomplete_suggestions.is_empty();
        self.selected_suggestion_index = if self.autocomplete_active { Some(0) } else { None };
        self.autocomplete_loading = false;
    }

    // Legacy method compatibility
    pub fn fields(&self) -> Vec<&str> {
        self.fields
            .iter()
            .map(|f| f.display_name.as_str())
            .collect()
    }

    pub fn get_display_value_for_field(&self, index: usize) -> &str {
        if let Some(display_text) = self.link_display_map.get(&index) {
            return display_text.as_str();
        }
        self.values
            .get(index)
            .map(|s| s.as_str())
            .unwrap_or("")
    }

    pub fn has_display_override(&self, index: usize) -> bool {
        self.link_display_map.contains_key(&index)
    }

    pub fn current_mode(&self) -> AppMode {
        self.app_mode
    }

    // Add missing methods that used to come from CanvasState trait
    pub fn has_unsaved_changes(&self) -> bool {
        self.has_unsaved_changes
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.has_unsaved_changes = changed;
    }

    pub fn current_field(&self) -> usize {
        self.current_field
    }

    pub fn set_current_field(&mut self, index: usize) {
        if index < self.fields.len() {
            self.current_field = index;
        }
        self.deactivate_autocomplete();
    }

    pub fn current_cursor_pos(&self) -> usize {
        self.current_cursor_pos
    }

    pub fn set_current_cursor_pos(&mut self, pos: usize) {
        self.current_cursor_pos = pos;
    }

    #[cfg(feature = "validation")]
    pub fn set_character_limits_rules(
        &mut self,
        rules: Vec<Option<CharLimitsRule>>,
    ) {
        if rules.len() == self.fields.len() {
            self.char_limits = rules;
        } else {
            tracing::warn!(
                "Character limits count {} != field count {} for {}.{}",
                rules.len(),
                self.fields.len(),
                self.profile_name,
                self.table_name
            );
        }
    }

    // This is the MAPPING. 
    // It figures out what the focus index means for this specific page.
    pub fn map_focus(&self, focus_index: usize) -> FocusTarget {
        if focus_index < self.fields.len() {
            FocusTarget::CanvasField(focus_index)
        } else if focus_index == self.fields.len() {
            FocusTarget::Button("save".into())
        } else {
            FocusTarget::Button("revert".into())
        }
    }
}

// Step 2: Implement DataProvider for FormState
impl DataProvider for FormState {
    fn field_count(&self) -> usize {
        self.fields.len()
    }

    fn field_name(&self, index: usize) -> &str {
        &self.fields[index].display_name
    }

    fn field_value(&self, index: usize) -> &str {
        &self.values[index]
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        if let Some(v) = self.values.get_mut(index) {
            *v = value;
            self.has_unsaved_changes = true;
        }
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        self.fields.get(field_index).map(|f| f.is_link).unwrap_or(false)
    }

    // Validation 1: Provide character-limit-based validation to canvas
    // Only compiled when the "validation" feature is enabled on canvas.
    #[cfg(feature = "validation")]
    fn validation_config(&self, index: usize) -> Option<ValidationConfig> {
        let rule = self.char_limits.get(index)?.as_ref()?;
        let mut limits = match (rule.min, rule.max) {
            (Some(min), Some(max)) => CharacterLimits::new_range(min, max),
            (None, Some(max)) => CharacterLimits::new(max),
            (Some(min), None) => CharacterLimits::new_range(min, usize::MAX),
            (None, None) => CharacterLimits::new(usize::MAX),
        };
        limits = limits.with_count_mode(rule.count_mode);
        if let Some(warn) = rule.warn_at {
            limits = limits.with_warning_threshold(warn);
        }
        Some(
            ValidationConfigBuilder::new()
                .with_character_limits(limits)
                .build(),
        )
    }
}

impl Focusable for FormState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut targets: Vec<FocusTarget> = (0..self.fields.len())
            .map(FocusTarget::CanvasField)
            .collect();
        targets
    }

    fn on_focus_change(&mut self, target: &FocusTarget) {
        if let FocusTarget::CanvasField(idx) = target {
            self.set_current_field(*idx);
        }
    }
}
