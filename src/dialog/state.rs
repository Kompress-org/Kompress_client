// src/dialog/state.rs
use crate::dialog::focus_intent::DialogFocusIntent;
use crate::ui::handlers::context::DialogPurpose;

pub type DialogData = tui_pages::DialogData<DialogPurpose>;
pub type DialogResult = tui_pages::DialogResult<DialogPurpose>;

#[derive(Default)]
pub struct DialogState {
    pub(crate) data: Option<DialogData>,
    pub(crate) focus_sender: Option<tokio::sync::mpsc::UnboundedSender<DialogFocusIntent>>,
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
    pub fn data(&self) -> Option<&DialogData> {
        self.data.as_ref()
    }

    pub fn is_loading(&self) -> bool {
        self.data.as_ref().map(|data| data.is_loading).unwrap_or(false)
    }

    /// The "New System" way:
    /// The FocusManager tells us which index was clicked.
    /// We just process the result and hide.
    pub fn handle_selection(&mut self, index: usize) -> DialogResult {
        let purpose = self.data.as_ref().and_then(|data| data.purpose);
        let result = if let Some(purpose) = purpose {
            DialogResult::Selected {
                purpose: Some(purpose),
                index,
            }
        } else {
            DialogResult::Dismissed
        };
        self.hide();
        result
    }
}
