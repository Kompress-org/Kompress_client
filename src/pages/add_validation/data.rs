#[derive(Clone, Debug)]
pub struct AddValidationState {
    pub profile_name: String,
    pub selected_table_id: Option<i64>,
    pub selected_table_name: Option<String>,
    pub target_column: String,
    pub validation_content: String,
    pub has_unsaved_changes: bool,
}

impl AddValidationState {
    pub fn new() -> Self {
        Self {
            profile_name: "default".to_string(),
            selected_table_id: None,
            selected_table_name: None,
            target_column: String::new(),
            validation_content: String::new(),
            has_unsaved_changes: false,
        }
    }
}

impl Default for AddValidationState {
    fn default() -> Self {
        Self::new()
    }
}
