// src/dialog/functions.rs
use crate::dialog::focus_intent::DialogFocusIntent;
use crate::dialog::DialogState;
use crate::ui::handlers::context::DialogPurpose;

impl DialogState {
    pub fn show(
        &mut self,
        title: &str,
        message: &str,
        buttons: Vec<String>,
        purpose: DialogPurpose,
    ) {
        self.data = Some(crate::dialog::state::DialogData::new(
            title,
            message,
            buttons.clone(),
            purpose,
        ));
        let _ = self
            .focus_sender
            .as_ref()
            .map(|s| s.send(DialogFocusIntent::Show(buttons)));
    }

    pub fn show_loading(&mut self, title: &str, message: &str) {
        self.data = Some(crate::dialog::state::DialogData::loading(title, message));
        let _ = self
            .focus_sender
            .as_ref()
            .map(|s| s.send(DialogFocusIntent::Show(vec![])));
    }

    pub fn update_content(&mut self, message: &str, buttons: Vec<String>, purpose: DialogPurpose) {
        if let Some(data) = &mut self.data {
            data.message = message.to_string();
            data.buttons = buttons.clone();
            data.purpose = Some(purpose);
            data.is_loading = false;
            let _ = self
                .focus_sender
                .as_ref()
                .map(|s| s.send(DialogFocusIntent::Show(buttons)));
        }
    }

    pub fn hide(&mut self) {
        self.data = None;
        let _ = self
            .focus_sender
            .as_ref()
            .map(|s| s.send(DialogFocusIntent::Hide));
    }

    pub fn is_visible(&self) -> bool {
        self.data.is_some()
    }
}
