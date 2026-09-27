// src/focus_manager/mod.rs

mod manager;
pub mod target;

pub use tui_pages::{ComponentId, SectionId};

pub const FORM_EDITOR: ComponentId = ComponentId(0);
pub const SCRIPT_EDITOR: ComponentId = ComponentId(1);
pub const GRID_INPUT: ComponentId = ComponentId(2);

pub type ClientPageSpec = tui_pages::PageSpec<crate::modes::handlers::event::ClientTuiApplication>;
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

pub fn register_page(spec: ClientPageSpec) -> FocusIntent {
    spec.into_focus_intent(None)
}

pub fn register_page_and_enter_section(
    spec: ClientPageSpec,
    section: SectionId,
    item: usize,
) -> FocusIntent {
    spec.into_focus_intent(Some(FocusTarget::SectionItem { section, item }))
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
