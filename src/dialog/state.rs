// src/dialog/state.rs
use crate::focus_manager::FocusIntent;
use crate::ui::handlers::context::DialogPurpose;

pub type DialogData = tui_pages::DialogData<DialogPurpose>;
pub type DialogResult = tui_pages::DialogResult<DialogPurpose>;

#[derive(Default)]
pub struct DialogState {
    pub(crate) data: Option<DialogData>,
    pub(crate) focus_sender: Option<tokio::sync::mpsc::UnboundedSender<FocusIntent>>,
}

impl DialogState {
    pub fn set_focus_sender(
        &mut self,
        sender: tokio::sync::mpsc::UnboundedSender<FocusIntent>,
    ) {
        self.focus_sender = Some(sender);
    }
}

impl DialogState {
    pub fn is_loading(&self) -> bool {
        self.data.as_ref().map(|data| data.is_loading).unwrap_or(false)
    }
}
