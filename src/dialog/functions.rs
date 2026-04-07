// src/dialog/functions.rs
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
        self.dialog_buttons = buttons;
        self.dialog_active_button_index = 0;
        self.purpose = Some(purpose);
        self.is_loading = false;
        self.dialog_show = true;
    }

    pub fn show_loading(&mut self, title: &str, message: &str) {
        self.dialog_title = title.to_string();
        self.dialog_message = message.to_string();
        self.dialog_buttons.clear();
        self.dialog_active_button_index = 0;
        self.purpose = None;
        self.is_loading = true;
        self.dialog_show = true;
    }

    pub fn update_content(&mut self, message: &str, buttons: Vec<String>, purpose: DialogPurpose) {
        if self.dialog_show {
            self.dialog_message = message.to_string();
            self.dialog_buttons = buttons;
            self.dialog_active_button_index = 0;
            self.purpose = Some(purpose);
            self.is_loading = false;
        }
    }

    pub fn hide(&mut self) {
        self.dialog_show = false;
        self.dialog_title.clear();
        self.dialog_message.clear();
        self.dialog_buttons.clear();
        self.dialog_active_button_index = 0;
        self.purpose = None;
        self.is_loading = false;
    }

    pub fn next_button(&mut self) {
        if !self.dialog_buttons.is_empty() {
            self.dialog_active_button_index =
                (self.dialog_active_button_index + 1) % self.dialog_buttons.len();
        }
    }

    pub fn previous_button(&mut self) {
        if !self.dialog_buttons.is_empty() {
            let len = self.dialog_buttons.len();
            self.dialog_active_button_index = (self.dialog_active_button_index + len - 1) % len;
        }
    }

    pub fn is_visible(&self) -> bool {
        self.dialog_show
    }
}
