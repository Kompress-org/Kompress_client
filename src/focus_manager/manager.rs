use super::target::{FocusTarget, Control};
use crate::dialog::state::DialogData;
use crate::focus_manager::FocusQuery;
use crate::focus_manager::ModeHint;
use crate::picker::PickerData;
use crate::ui::handlers::context::DialogPurpose;
use tui_pages::FocusController;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayPayload {
    Dialog(DialogData),
    Picker(PickerData),
}

pub trait FocusManagerExt {
    fn current_target(&self) -> Option<FocusTarget>;
    fn is_target_focused(&self, target: &FocusTarget) -> bool;
    fn is_on_canvas_target(&self) -> bool;
    fn is_on_button_target(&self) -> bool;
    fn mode_hint(&self) -> ModeHint;
    fn is_overlay_target_open(&self, target: &FocusTarget) -> bool;
    fn is_dialog_visible(&self) -> bool;
    fn get_dialog_data(&self) -> Option<DialogData>;
    fn get_dialog_index(&self) -> Option<usize>;
    fn get_dialog_purpose(&self) -> Option<DialogPurpose>;
    fn with_picker<R>(&self, f: impl FnOnce(&PickerData) -> R) -> Option<R>;
    fn with_picker_mut<R>(&mut self, f: impl FnOnce(&mut PickerData) -> R) -> Option<R>;
    fn apply_client_focus_intent(
        &mut self,
        intent: tui_pages::FocusIntent<Control, OverlayPayload>,
    );
    fn is_inside_section(&self) -> bool;
    fn query_target(&self) -> FocusQuery;
    fn current_with_canvas(&self, canvas_field: Option<usize>) -> Option<FocusTarget>;
    fn client_targets(&self) -> Vec<FocusTarget>;
    fn client_index(&self) -> usize;
}

impl FocusManagerExt for tui_pages::FocusManager<Control, OverlayPayload> {
    fn current_target(&self) -> Option<FocusTarget> {
        match self.overlay() {
            Some(tui_pages::OverlayFocus::Simple(kind)) => Some(kind_to_target(kind)),
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(_),
                index,
                ..
            }) => Some(FocusTarget::ModalItem(*index)),
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Picker(_),
                ..
            }) => Some(FocusTarget::Overlay(crate::focus_manager::Control::Picker)),
            None => self.current(),
        }
    }

    fn is_target_focused(&self, target: &FocusTarget) -> bool {
        self.current_target().as_ref() == Some(target)
    }

    fn is_on_canvas_target(&self) -> bool {
        self.current_target()
            .map(|target| target.is_canvas())
            .unwrap_or(false)
    }

    fn is_on_button_target(&self) -> bool {
        self.current_target()
            .map(|target| target.is_button())
            .unwrap_or(false)
    }

    fn mode_hint(&self) -> ModeHint {
        use crate::focus_manager::KeyMode::Global;
        let backup = ModeHint::Stack(&[Global]);
        self.current_target()
            .map(|target| crate::focus_manager::target::mode_hint(&target))
            .unwrap_or(backup)
    }

    fn is_overlay_target_open(&self, target: &FocusTarget) -> bool {
        self.is_overlay_open(target)
    }

    fn is_dialog_visible(&self) -> bool {
        matches!(
            self.overlay(),
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(_),
                ..
            })
        )
    }

    fn get_dialog_data(&self) -> Option<DialogData> {
        match self.overlay() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(data),
                ..
            }) => Some(data.clone()),
            _ => None,
        }
    }

    fn get_dialog_index(&self) -> Option<usize> {
        match self.overlay() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(_),
                index,
                ..
            }) => Some(*index),
            _ => None,
        }
    }

    fn get_dialog_purpose(&self) -> Option<DialogPurpose> {
        match self.overlay() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Dialog(data),
                ..
            }) => data.purpose,
            _ => None,
        }
    }

    fn with_picker<R>(&self, f: impl FnOnce(&PickerData) -> R) -> Option<R> {
        match self.overlay() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Picker(data),
                ..
            }) => Some(f(data)),
            _ => None,
        }
    }

    fn with_picker_mut<R>(&mut self, f: impl FnOnce(&mut PickerData) -> R) -> Option<R> {
        match self.overlay_mut() {
            Some(tui_pages::OverlayFocus::Modal {
                data: OverlayPayload::Picker(data),
                index,
                count,
                ..
            }) => {
                let result = f(data);
                *count = data.filtered_len();
                *index = data
                    .rows.selected_visible_index()
                    .unwrap_or(0)
                    .min(count.saturating_sub(1));
                Some(result)
            }
            _ => None,
        }
    }

    fn apply_client_focus_intent(
        &mut self,
        intent: tui_pages::FocusIntent<Control, OverlayPayload>,
    ) {
        if let tui_pages::FocusIntent::Set(tui_pages::FocusTarget::SectionItem { section, item }) =
            intent
        {
            self.enter_section_at(section, item.saturating_add(1), item);
            sync_picker_selection_from_modal_index(self);
            return;
        }

        self.apply_focus_intent(intent);
        sync_picker_selection_from_modal_index(self);
    }

    fn is_inside_section(&self) -> bool {
        matches!(
            self.current(),
            Some(tui_pages::FocusTarget::SectionItem { .. })
        )
    }

    fn query_target(&self) -> FocusQuery {
        FocusQuery {
            current: self.current_target(),
        }
    }

    fn current_with_canvas(&self, canvas_field: Option<usize>) -> Option<FocusTarget> {
        let target = self.current_target()?;

        if matches!(target, FocusTarget::CanvasField(_)) {
            if let Some(field) = canvas_field {
                return Some(FocusTarget::CanvasField(field));
            }
        }

        Some(target)
    }

    fn client_targets(&self) -> Vec<FocusTarget> {
        self.targets()
            .iter()
            .cloned()
            
            .collect()
    }

    fn client_index(&self) -> usize {
        let targets = self.client_targets();
        match self.current() {
            Some(FocusTarget::SectionItem { section, .. }) => targets
                .iter()
                .position(|target| matches!(target, FocusTarget::Section(id) if *id == section))
                .unwrap_or(0),
            Some(current) => targets
                .iter()
                .position(|target| target == &current)
                .unwrap_or(0),
            None => 0,
        }
    }
}

fn kind_to_target(kind: &Control) -> FocusTarget {
    match kind {
        Control::Button(index) => FocusTarget::Button(crate::focus_manager::Control::Button((*index).into())),
        Control::CommandBar => FocusTarget::Overlay(crate::focus_manager::Control::CommandBar),
        Control::SearchPalette => FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette),
        Control::FindFilePalette => FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette),
        Control::Sidebar => FocusTarget::Overlay(crate::focus_manager::Control::Sidebar),
        Control::Picker => FocusTarget::Overlay(crate::focus_manager::Control::Picker),
    }
}

fn sync_picker_selection_from_modal_index(
    focus: &mut tui_pages::FocusManager<Control, OverlayPayload>,
) {
    let Some(tui_pages::FocusTarget::ModalItem(index)) = focus.current() else {
        return;
    };

    if let Some(tui_pages::OverlayFocus::Modal {
        data: OverlayPayload::Picker(data),
        ..
    }) = focus.overlay_mut()
    {
        data.set_selected_filtered_index(Some(index));
    }
}
