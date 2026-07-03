use crate::executor::action::AppAction;

pub fn close_buffer_or_confirm(_has_unsaved_changes: bool) -> AppAction {
    AppAction::CloseCurrentBuffer
}
