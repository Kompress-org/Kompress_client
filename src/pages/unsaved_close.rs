use crate::executor::action::AppAction;

pub fn close_buffer_or_confirm(has_unsaved_changes: bool) -> AppAction {
    if has_unsaved_changes {
        return AppAction::ShowDialog {
            title: crate::tr!("dialog-close-unsaved-buffer-title"),
            message: crate::tr!("dialog-close-unsaved-buffer-message"),
            buttons: vec![crate::tr!("common-cancel"), crate::tr!("common-discard")],
            purpose: crate::ui::handlers::context::DialogPurpose::ConfirmCloseUnsavedBuffer,
        };
    }

    AppAction::CloseCurrentBuffer
}
