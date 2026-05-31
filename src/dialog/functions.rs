// src/dialog/functions.rs
use crate::dialog::DialogState;
use crate::focus_manager::FocusIntent;
use crate::ui::handlers::context::DialogPurpose;

impl DialogState {
    pub fn show(
        &mut self,
        title: &str,
        message: &str,
        buttons: Vec<String>,
        purpose: DialogPurpose,
    ) {
        let data = crate::dialog::state::DialogData::new(
            title,
            message,
            buttons,
            purpose,
        );
        self.data = Some(data.clone());
        let _ = self
            .focus_sender
            .as_ref()
            .map(|s| s.send(FocusIntent::ShowDialog(data)));
    }

    pub fn show_loading(&mut self, title: &str, message: &str) {
        let data = crate::dialog::state::DialogData::loading(title, message);
        self.data = Some(data.clone());
        let _ = self
            .focus_sender
            .as_ref()
            .map(|s| s.send(FocusIntent::ShowDialog(data)));
    }

    pub fn update_content(&mut self, message: &str, buttons: Vec<String>, purpose: DialogPurpose) {
        if let Some(data) = &mut self.data {
            data.message = message.to_string();
            data.buttons = buttons;
            data.purpose = Some(purpose);
            data.is_loading = false;
            let _ = self
                .focus_sender
                .as_ref()
                .map(|s| s.send(FocusIntent::UpdateDialog(data.clone())));
        }
    }

    pub fn hide(&mut self) {
        self.data = None;
        let _ = self
            .focus_sender
            .as_ref()
            .map(|s| s.send(FocusIntent::ClearOverlay));
    }

}
