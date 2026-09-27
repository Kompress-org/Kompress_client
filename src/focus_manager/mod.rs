// src/focus_manager/mod.rs

pub mod focusable;
mod manager;
pub mod target;

pub type PageFocusBuilder = tui_pages::PageFocusBuilder<Control>;
pub use focusable::PageFocus;
pub use tui_pages::Focusable;
pub use manager::{FocusManagerExt, OverlayPayload};
pub use target::{FocusTarget, KeyMode, ModeHint, Control, PageButton};

pub type ClientFocusManager = tui_pages::FocusManager<Control, OverlayPayload>;
pub type FocusIntent = tui_pages::FocusIntent<Control, OverlayPayload>;
pub type FocusQuery = tui_pages::FocusQuery<Control>;

pub fn focus_set(target: FocusTarget) -> FocusIntent {
    FocusIntent::Set(target)
}

pub fn focus_open(target: FocusTarget) -> FocusIntent {
    FocusIntent::Open(target)
}

pub fn focus_close(target: FocusTarget) -> FocusIntent {
    FocusIntent::Close(target)
}

pub fn register_page(targets: Vec<FocusTarget>) -> FocusIntent {
    FocusIntent::RegisterPage(targets)
}

pub fn register_page_and_enter_section(
    targets: Vec<FocusTarget>,
    section: usize,
    item_count: usize,
    item: usize,
) -> FocusIntent {
    FocusIntent::RegisterPageAndEnterSection {
        targets: targets,
        section,
        item_count,
        item,
    }
}

pub fn show_dialog(data: crate::dialog::state::DialogData) -> FocusIntent {
    let count = data.buttons.len();
    FocusIntent::ShowModal {
        data: OverlayPayload::Dialog(data),
        count,
    }
}

pub fn show_loading(title: impl Into<String>, message: impl Into<String>) -> FocusIntent {
    show_dialog(crate::dialog::state::DialogData::loading(title, message))
}

pub fn update_dialog(data: crate::dialog::state::DialogData) -> FocusIntent {
    let count = data.buttons.len();
    FocusIntent::UpdateModal {
        data: OverlayPayload::Dialog(data),
        count,
    }
}

pub fn show_picker(data: crate::picker::PickerData) -> FocusIntent {
    let count = data.filtered_len();
    FocusIntent::ShowModal {
        data: OverlayPayload::Picker(data),
        count,
    }
}
