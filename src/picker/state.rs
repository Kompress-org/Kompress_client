#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickerEntry {
    pub label: String,
    pub preview_lines: Vec<String>,
}

impl PickerEntry {
    pub fn new<L: Into<String>>(label: L, preview_lines: Vec<String>) -> Self {
        Self {
            label: label.into(),
            preview_lines,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickerData {
    pub title: Option<String>,
    pub query: String,
    pub query_placeholder: String,
    pub entries: Vec<PickerEntry>,
    pub selected_index: Option<usize>,
    pub empty_preview: String,
}

impl PickerData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_entries(entries: Vec<PickerEntry>) -> Self {
        let selected_index = if entries.is_empty() { None } else { Some(0) };
        Self {
            entries,
            selected_index,
            ..Self::default()
        }
    }

    pub fn selected_entry(&self) -> Option<&PickerEntry> {
        self.selected_index.and_then(|index| self.entries.get(index))
    }

    pub fn count_label(&self) -> String {
        match self.selected_index {
            Some(index) if !self.entries.is_empty() => {
                format!("{}/{}", index + 1, self.entries.len())
            }
            _ => format!("0/{}", self.entries.len()),
        }
    }
}
