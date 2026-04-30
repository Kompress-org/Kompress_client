// src/pages/forms/state.rs

use crate::focus_manager::{FocusTarget, Focusable};
use crate::pages::forms::scripts::FormTableScript;
use crate::services::grpc_client::GrpcClient;
#[cfg(feature = "validation")]
use canvas::validation::limits::CountMode;
use canvas::{AppMode, DataProvider};
#[cfg(feature = "validation")]
use canvas::{CharacterLimits, ValidationConfig, ValidationConfigBuilder};
use common::proto::komp_ac::search::search_response::Hit;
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
    pub original_display_name: String,
    pub display_name: String,
    pub data_key: String,
    pub data_type: String,
    pub is_link: bool,
    pub is_computed: bool,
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
    pub has_unsaved_changes: bool,
    pub autocomplete_active: bool,
    pub autocomplete_suggestions: Vec<Hit>,
    pub selected_suggestion_index: Option<usize>,
    pub autocomplete_loading: bool,
    pub link_display_map: HashMap<usize, String>,
    pub app_mode: AppMode,
    pub table_scripts: Vec<FormTableScript>,
    pub related_row_cache: HashMap<String, HashMap<String, String>>,
    pub table_column_types: HashMap<String, HashMap<String, String>>,
    pub computed_recompute_version: u64,
    pub edit_version: u64,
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

    pub fn new(profile_name: String, table_name: String, fields: Vec<FieldDefinition>) -> Self {
        let table_column_types = Self::build_current_table_column_types(&table_name, &fields);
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
            has_unsaved_changes: false,
            autocomplete_active: false,
            autocomplete_suggestions: Vec::new(),
            selected_suggestion_index: None,
            autocomplete_loading: false,
            link_display_map: HashMap::new(),
            app_mode: canvas::AppMode::ReadOnly,
            table_scripts: Vec::new(),
            related_row_cache: HashMap::new(),
            table_column_types,
            computed_recompute_version: 0,
            edit_version: 0,
            char_limits: vec![None; len],
        }
    }

    fn build_current_table_column_types(
        table_name: &str,
        fields: &[FieldDefinition],
    ) -> HashMap<String, HashMap<String, String>> {
        let current_table_types = fields
            .iter()
            .map(|field| (field.data_key.clone(), field.data_type.clone()))
            .collect::<HashMap<_, _>>();

        let mut table_column_types = HashMap::new();
        table_column_types.insert(table_name.to_string(), current_table_types);
        table_column_types
    }

    pub fn set_table_scripts(&mut self, scripts: Vec<FormTableScript>) {
        self.table_scripts = scripts;

        let computed_targets = self
            .table_scripts
            .iter()
            .filter(|script| script.client_evaluable)
            .map(|script| script.target_column.as_str())
            .collect::<std::collections::HashSet<_>>();

        for field in &mut self.fields {
            field.is_computed = computed_targets.contains(field.data_key.as_str());
            field.display_name = if field.is_computed {
                format!("{} [auto]", field.original_display_name)
            } else {
                field.original_display_name.clone()
            };
        }
    }

    pub fn field_value_by_key(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .position(|field| field.data_key == key)
            .and_then(|idx| self.values.get(idx))
            .map(|value| value.as_str())
    }

    pub fn is_link_field(&self, index: usize) -> bool {
        self.fields
            .get(index)
            .map(|field| field.is_link)
            .unwrap_or(false)
    }

    pub fn invalidate_pending_computed_recompute(&mut self) {
        self.computed_recompute_version = self.computed_recompute_version.wrapping_add(1);
    }

    pub fn next_computed_recompute_version(&mut self) -> u64 {
        self.invalidate_pending_computed_recompute();
        self.computed_recompute_version
    }

    pub fn bump_edit_version(&mut self) {
        self.edit_version = self.edit_version.wrapping_add(1);
    }

    pub fn set_field_value_with_mode(&mut self, index: usize, value: String, mark_unsaved: bool) {
        if let Some(current) = self.values.get_mut(index) {
            if *current != value {
                *current = value;
                if mark_unsaved {
                    self.bump_edit_version();
                    self.has_unsaved_changes = true;
                }
            }
        }
    }

    pub async fn ensure_table_type_cache(
        &mut self,
        grpc_client: &mut GrpcClient,
        table_name: &str,
    ) -> anyhow::Result<()> {
        if self.table_column_types.contains_key(table_name) {
            return Ok(());
        }

        let structure = grpc_client
            .get_table_structure(self.profile_name.clone(), table_name.to_string())
            .await?;

        let columns = structure
            .columns
            .into_iter()
            .map(|column| (column.name, column.data_type))
            .collect::<HashMap<_, _>>();

        self.table_column_types
            .insert(table_name.to_string(), columns);
        Ok(())
    }

    pub fn get_display_name_for_hit(&self, hit: &Hit) -> String {
        if let Ok(content_map) =
            serde_json::from_str::<HashMap<String, serde_json::Value>>(&hit.content_json)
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
        self.bump_edit_version();
        self.has_unsaved_changes = false;
        if self.total_count > 0 {
            self.current_position = self.total_count + 1;
        } else {
            self.current_position = 1;
        }
        self.deactivate_autocomplete();
        self.link_display_map.clear();
        self.related_row_cache.clear();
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
        self.bump_edit_version();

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
        self.selected_suggestion_index = if self.autocomplete_active {
            Some(0)
        } else {
            None
        };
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
        self.values.get(index).map(|s| s.as_str()).unwrap_or("")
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

    #[cfg(feature = "validation")]
    pub fn set_character_limits_rules(&mut self, rules: Vec<Option<CharLimitsRule>>) {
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
        } else {
            // TODO form have no buttons this never happens, fix later i dont have metal focus rn
            tracing::debug!("something is wrong bro");
            FocusTarget::CanvasField(focus_index)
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
        if self
            .fields
            .get(index)
            .map(|field| field.is_computed)
            .unwrap_or(false)
        {
            return;
        }
        if let Some(v) = self.values.get_mut(index) {
            if *v != value {
                *v = value;
                self.bump_edit_version();
                self.has_unsaved_changes = true;
            }
        }
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        self.fields
            .get(field_index)
            .map(|f| f.is_link)
            .unwrap_or(false)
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

    fn is_computed_field(&self, field_index: usize) -> bool {
        self.fields
            .get(field_index)
            .map(|field| field.is_computed)
            .unwrap_or(false)
    }

    fn computed_field_value(&self, field_index: usize) -> Option<String> {
        self.fields
            .get(field_index)
            .filter(|field| field.is_computed)
            .and_then(|_| self.values.get(field_index).cloned())
    }
}

impl Focusable for FormState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        // Buttons would be added by the page if needed
        vec![FocusTarget::CanvasField(0)] // Placeholder index
    }
}

#[cfg(test)]
mod tests {
    use super::{FieldDefinition, FormState};
    use canvas::AppMode;

    #[test]
    fn forms_start_in_normal_mode() {
        let state = FormState::new(
            "profile".to_string(),
            "table".to_string(),
            vec![FieldDefinition {
                original_display_name: "Name".to_string(),
                display_name: "Name".to_string(),
                data_key: "name".to_string(),
                data_type: "text".to_string(),
                is_link: false,
                is_computed: false,
                link_target_table: None,
            }],
        );

        assert_eq!(state.current_mode(), AppMode::ReadOnly);
    }
}
