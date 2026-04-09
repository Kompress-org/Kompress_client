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
        self.dialog_title = title.to_string();
        self.dialog_message = message.to_string();
        self.dialog_buttons = buttons.clone();
        self.purpose = Some(purpose);
        self.is_loading = false;
        self.dialog_show = true;
        let _ = self
            .focus_sender
            .as_ref()
            .map(|s| s.send(DialogFocusIntent::Show(buttons)));
    }

    pub fn show_loading(&mut self, title: &str, message: &str) {
        self.dialog_title = title.to_string();
        self.dialog_message = message.to_string();
        self.dialog_buttons.clear();
        self.purpose = None;
        self.is_loading = true;
        self.dialog_show = true;
        let _ = self
            .focus_sender
            .as_ref()
            .map(|s| s.send(DialogFocusIntent::Show(vec![])));
    }

    pub fn update_content(&mut self, message: &str, buttons: Vec<String>, purpose: DialogPurpose) {
        if self.dialog_show {
            self.dialog_message = message.to_string();
            self.dialog_buttons = buttons.clone();
            self.purpose = Some(purpose);
            self.is_loading = false;
            let _ = self
                .focus_sender
                .as_ref()
                .map(|s| s.send(DialogFocusIntent::Show(buttons)));
        }
    }

    pub fn hide(&mut self) {
        self.dialog_show = false;
        self.dialog_title.clear();
        self.dialog_message.clear();
        self.dialog_buttons.clear();
        self.purpose = None;
        self.is_loading = false;
        let _ = self
            .focus_sender
            .as_ref()
            .map(|s| s.send(DialogFocusIntent::Hide));
    }

    pub fn is_visible(&self) -> bool {
        self.dialog_show
    }
}
