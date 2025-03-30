// src/state/pages/form.rs
use crate::config::colors::themes::Theme;
use ratatui::layout::Rect;
use ratatui::Frame;
use async_trait::async_trait;
use crate::modes::handlers::read_only::ReadOnlyHandler;
use crate::tui::terminal::GrpcClient;

pub struct FormState {
    pub id: i64,
    pub fields: Vec<String>, // Use Vec<String> for dynamic field names
    pub values: Vec<String>, // Store field values dynamically
    pub current_field: usize,
    pub has_unsaved_changes: bool,
    pub current_cursor_pos: usize,
}

#[async_trait::async_trait]
impl ReadOnlyHandler for FormState {
    async fn handle_read_only_action(
        &mut self,
        action: &str,
        grpc_client: &mut GrpcClient,
        current_position: &mut u64,
        total_count: u64,
    ) -> Result<String, Box<dyn std::error::Error>> {
        match action {
            "previous_entry" => {
                let new_position = current_position.saturating_sub(1);
                if new_position >= 1 {
                    *current_position = new_position;
                    let response = grpc_client.get_adresar_by_position(*current_position).await?;
                    self.update_from_response(response);
                    Ok(format!("Loaded entry {}", *current_position))
                } else {
                    Ok("Already at first entry".into())
                }
            },
            "next_entry" => {
                if *current_position < total_count {
                    *current_position += 1;
                    let response = grpc_client.get_adresar_by_position(*current_position).await?;
                    self.update_from_response(response);
                    Ok(format!("Loaded entry {}", *current_position))
                } else {
                    self.reset_to_empty();
                    Ok("New entry mode".into())
                }
            },
            "move_down" => {
                self.current_field = (self.current_field + 1) % self.fields.len();
                let current_input = self.get_current_input();
                let max_pos = current_input.len().saturating_sub(1);
                self.current_cursor_pos = self.current_cursor_pos.min(max_pos);
                Ok("".into())
            },
            "move_up" => {
                if self.current_field == 0 {
                    self.current_field = self.fields.len() - 1;
                } else {
                    self.current_field = self.current_field.saturating_sub(1);
                }
                let current_input = self.get_current_input();
                let max_pos = current_input.len().saturating_sub(1);
                self.current_cursor_pos = self.current_cursor_pos.min(max_pos);
                Ok("".into())
            },
            _ => Ok(format!("Unknown action: {}", action))
        }
    }

    fn adjust_cursor_position(&mut self, ideal_column: &mut usize) {
        let current_input = self.get_current_input();
        let max_pos = current_input.len().saturating_sub(1);
        self.current_cursor_pos = (*ideal_column).min(max_pos);
        *ideal_column = self.current_cursor_pos;
    }
}

impl FormState {
    /// Create a new FormState with dynamic fields.
    pub fn new(fields: Vec<String>) -> Self {
        let values = vec![String::new(); fields.len()]; // Initialize values for each field
        FormState {
            id: 0,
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
        total_count: u64,
        current_position: u64,
    ) {
        let fields: Vec<&str> = self.fields.iter().map(|s| s.as_str()).collect();
        let values: Vec<&String> = self.values.iter().collect();

        crate::components::form::form::render_form(
            f,
            area,
            self,
            &fields,
            &self.current_field,
            &values,
            theme,
            is_edit_mode,
            total_count,
            current_position,
        );
    }

    pub fn reset_to_empty(&mut self) {
        self.id = 0; // Reset ID to 0 for new entries
        self.values.iter_mut().for_each(|v| v.clear()); // Clear all values
        self.has_unsaved_changes = false;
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

    fn update_from_response(&mut self, response: common::proto::multieko2::adresar::AdresarResponse) {
        self.id = response.id;
        self.values = vec![
            response.firma, response.kz, response.drc,
            response.ulica, response.psc, response.mesto,
            response.stat, response.banka, response.ucet,
            response.skladm, response.ico, response.kontakt,
            response.telefon, response.skladu, response.fax,
        ];
    }
}
