// src/state/pages/form.rs

use std::collections::HashMap; // NEW
use crate::config::colors::themes::Theme;
use ratatui::layout::Rect;
use ratatui::Frame;
use crate::state::app::highlight::HighlightState;
use crate::state::pages::canvas_state::CanvasState;
use crate::state::app::state::AppState;
use crate::components::common::search_palette::render_search_palette;

pub struct FormState {
    pub id: i64,
    // NEW fields for dynamic table context
    pub profile_name: String,
    pub table_name: String,
    pub total_count: u64,
    pub current_position: u64, // 1-based index, 0 or total_count + 1 for new entry

    pub fields: Vec<String>, // Already dynamic, which is good
    pub values: Vec<String>,
    pub current_field: usize,
    pub has_unsaved_changes: bool,
    pub current_cursor_pos: usize,
}

impl FormState {
    /// Creates a new, empty FormState for a given table.
    /// The position defaults to 1, representing either the first record
    /// or the position for a new entry if the table is empty.
    pub fn new(
        profile_name: String,
        table_name: String,
        fields: Vec<String>,
    ) -> Self {
        let values = vec![String::new(); fields.len()];
        FormState {
            id: 0, // Default to 0, indicating a new or unloaded record
            profile_name,
            table_name,
            total_count: 0, // Will be fetched after initialization
            // FIX: Default to 1. A position of 0 is an invalid state.
            current_position: 1,
            fields,
            values,
            current_field: 0,
            has_unsaved_changes: false,
            current_cursor_pos: 0,
        }
    }

    pub fn render(
        &self,
        f: &mut Frame,
        area: Rect,
        theme: &Theme,
        is_edit_mode: bool,
        highlight_state: &HighlightState,
        app_state: &AppState,
    ) {
        let fields_str_slice: Vec<&str> =
            self.fields.iter().map(|s| s.as_str()).collect();
        let values_str_slice: Vec<&String> = self.values.iter().collect();

        crate::components::form::form::render_form(
            f,
            area,
            self, // Pass self as CanvasState
            &fields_str_slice,
            &self.current_field,
            &values_str_slice,
            &self.table_name,
            theme,
            is_edit_mode,
            highlight_state,
            self.total_count,
            self.current_position,
        );

        if app_state.ui.show_search_palette {
            if let Some(search_state) = &app_state.search_state {
                render_search_palette(f, f.size(), theme, search_state);
            }
        }
    }

    /// Resets the form to a state for creating a new entry.
    /// It clears all values and sets the position to be one after the last record.
    pub fn reset_to_empty(&mut self) {
        self.id = 0;
        self.values.iter_mut().for_each(|v| v.clear());
        self.current_field = 0;
        self.current_cursor_pos = 0;
        self.has_unsaved_changes = false;
        // Set the position for a new entry.
        if self.total_count > 0 {
            self.current_position = self.total_count + 1;
        } else {
            self.current_position = 1; // If table is empty, new record is at position 1
        }
    }

    pub fn get_current_input(&self) -> &str {
        self.values
            .get(self.current_field)
            .map(|s| s.as_str())
            .unwrap_or("")
    }

    pub fn get_current_input_mut(&mut self) -> &mut String {
        self.values
            .get_mut(self.current_field)
            .expect("Invalid current_field index")
    }

    /// Updates the form's values from a data response and sets its position.
    /// This is the single source of truth for populating the form after a data fetch.
    pub fn update_from_response(
        &mut self,
        response_data: &HashMap<String, String>,
        // FIX: Add new_position to make this method authoritative.
        new_position: u64,
    ) {
        // Create a new vector for the values, ensuring they are in the correct order.
        self.values = self.fields.iter().map(|field_from_schema| {
            // For each field from our schema, find the corresponding key in the
            // response data by doing a case-insensitive comparison.
            response_data
                .iter()
                .find(|(key_from_data, _)| key_from_data.eq_ignore_ascii_case(field_from_schema))
                .map(|(_, value)| value.clone()) // If found, clone its value.
                .unwrap_or_default() // If not found, use an empty string.
        }).collect();

        // Now, do the same case-insensitive lookup for the 'id' field.
        let id_str_opt = response_data
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("id"))
            .map(|(_, v)| v);

        if let Some(id_str) = id_str_opt {
            if let Ok(parsed_id) = id_str.parse::<i64>() {
                self.id = parsed_id;
            } else {
                tracing::error!( "Failed to parse 'id' field '{}' for table {}.{}", id_str, self.profile_name, self.table_name);
                self.id = 0;
            }
        } else {
            self.id = 0;
        }

        // FIX: Set the position from the provided parameter.
        self.current_position = new_position;
        self.has_unsaved_changes = false;
        self.current_field = 0;
        self.current_cursor_pos = 0;
    }
}

impl CanvasState for FormState {
    fn current_field(&self) -> usize {
        self.current_field
    }

    fn current_cursor_pos(&self) -> usize {
        self.current_cursor_pos
    }

    fn has_unsaved_changes(&self) -> bool {
        self.has_unsaved_changes
    }

    fn inputs(&self) -> Vec<&String> {
        self.values.iter().collect()
    }

    fn get_current_input(&self) -> &str {
        // Re-use the struct's own method
        FormState::get_current_input(self)
    }

    fn get_current_input_mut(&mut self) -> &mut String {
        // Re-use the struct's own method
        FormState::get_current_input_mut(self)
    }

    fn fields(&self) -> Vec<&str> {
        self.fields.iter().map(|s| s.as_str()).collect()
    }

    fn set_current_field(&mut self, index: usize) {
        if index < self.fields.len() {
            self.current_field = index;
        }
    }

    fn set_current_cursor_pos(&mut self, pos: usize) {
        self.current_cursor_pos = pos;
    }

    fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.has_unsaved_changes = changed;
    }

    fn get_suggestions(&self) -> Option<&[String]> {
        None
    }

    fn get_selected_suggestion_index(&self) -> Option<usize> {
        None
    }
}
