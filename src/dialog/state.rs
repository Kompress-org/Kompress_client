// src/dialog/state.rs
use crate::dialog::focus_intent::DialogFocusIntent;
use crate::ui::handlers::context::DialogPurpose;

pub enum DialogResult {
    Dismissed,
    Selected {
        purpose: DialogPurpose,
        index: usize,
    },
}

pub struct DialogState {
    pub dialog_show: bool,
    pub dialog_title: String,
    pub dialog_message: String,
    pub dialog_buttons: Vec<String>,
    pub purpose: Option<DialogPurpose>,
    pub is_loading: bool,
    pub(crate) focus_sender: Option<tokio::sync::mpsc::UnboundedSender<DialogFocusIntent>>,
}

impl Default for DialogState {
    fn default() -> Self {
        Self {
            dialog_show: false,
            dialog_title: String::new(),
            dialog_message: String::new(),
            dialog_buttons: Vec::new(),
            purpose: None,
            is_loading: false,
            focus_sender: None,
        }
    }
}

impl DialogState {
    pub fn set_focus_sender(
        &mut self,
        sender: tokio::sync::mpsc::UnboundedSender<DialogFocusIntent>,
    ) {
        self.focus_sender = Some(sender);
    }
}

impl DialogState {
    /// The "New System" way:
    /// The FocusManager tells us which index was clicked.
    /// We just process the result and hide.
    pub fn handle_selection(&mut self, index: usize) -> DialogResult {
        let result = if let Some(purpose) = self.purpose.clone() {
            DialogResult::Selected { purpose, index }
        } else {
            DialogResult::Dismissed
        };
        self.hide();
        result
    }
}
