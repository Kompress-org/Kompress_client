// src/focus_manager/mod.rs

mod builder;
pub mod focusable;
mod manager;
mod query;
pub mod target;

pub use builder::PageFocusBuilder;
pub use focusable::Focusable;
pub use manager::{FocusManagerExt, OverlayPayload};
pub use query::*;
pub use target::{FocusTarget, KeyMode, ModeHint, OverlayKind};

pub type ClientFocusManager = tui_pages::FocusManager<OverlayKind, OverlayPayload>;
pub type FocusIntent = tui_pages::FocusIntent<OverlayKind, OverlayPayload>;

pub fn focus_set(target: FocusTarget) -> FocusIntent {
    FocusIntent::Set(target.to_tui())
}

pub fn focus_open(target: FocusTarget) -> FocusIntent {
    FocusIntent::Open(target.to_tui())
}

pub fn focus_close(target: FocusTarget) -> FocusIntent {
    FocusIntent::Close(target.to_tui())
}

pub fn register_page(targets: Vec<FocusTarget>) -> FocusIntent {
    FocusIntent::RegisterPage(FocusTarget::to_tui_vec(targets))
}

pub fn register_page_and_enter_section(
    targets: Vec<FocusTarget>,
    section: usize,
    item_count: usize,
    item: usize,
) -> FocusIntent {
    FocusIntent::RegisterPageAndEnterSection {
        targets: FocusTarget::to_tui_vec(targets),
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
