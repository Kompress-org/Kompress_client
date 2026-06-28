use crate::executor::action::AppAction;
use crate::ui::handlers::context::DialogPurpose;

pub fn close_buffer_or_confirm(has_unsaved_changes: bool) -> AppAction {
    if has_unsaved_changes {
        AppAction::ShowDialog {
            title: crate::tr!("dialog-close-unsaved-buffer-title"),
            message: crate::tr!("dialog-close-unsaved-buffer-message"),
            buttons: vec![
                crate::tr!("common-return"),
                crate::tr!("common-force-close"),
            ],
            purpose: DialogPurpose::ConfirmCloseUnsavedBuffer,
        }
    } else {
        AppAction::CloseCurrentBuffer
    }
}
