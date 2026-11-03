// src/buffer/functions/buffer.rs

use crate::buffer::state::AppView;
use crate::buffer::state::{BufferState, PaneEditors};

pub fn get_view_layer(view: &AppView) -> u8 {
    match view {
        AppView::Intro => 1,
        AppView::Auth
        | AppView::Connections
        | AppView::Login
        | AppView::Welcome
        | AppView::Register
        | AppView::SshLogin
        | AppView::SshKeys
        | AppView::Security
        | AppView::VerifyLogin
        | AppView::ChangePassword
        | AppView::ResetPassword
        | AppView::Admin
        | AppView::NonAdmin
        | AppView::PostingTemplates { .. }
        | AppView::Keybindings
        | AppView::AddValidation { .. }
        | AppView::AddValidationSet { .. }
        | AppView::AddValidationRule { .. }
        | AppView::AddValidationRulePicker { .. }
        | AppView::AddTable { .. }
        | AppView::AddLogic { .. }
        | AppView::Import { .. }
        | AppView::Export { .. }
        | AppView::Scratch => 2,
        AppView::Print { context: Some(_) } => 3,
        AppView::Print { context: None } => 2,
        AppView::PrintPreview { data } if data.context.is_some() => 3,
        AppView::PrintPreview { .. } => 2,
        AppView::Form(_) | AppView::FormBuffer { .. } => 3,
        AppView::Preview { .. } => 3,
        AppView::PostingTemplate { .. } => 3,
        AppView::RateChoice { .. } => 3,
        AppView::Accounting { .. } => 3,
    }
}

/// Switches the active buffer index.
pub fn switch_buffer(
    buffer_state: &mut BufferState,
    pane_editors: &mut PaneEditors,
    next: bool,
) -> bool {
    if buffer_state.history.len() <= 1 {
        return false;
    }

    let len = buffer_state.history.len();
    let current_index = buffer_state.active_index;
    let new_index = if next {
        (current_index + 1) % len
    } else {
        (current_index + len - 1) % len
    };

    if new_index != current_index {
        buffer_state.active_index = new_index;
        pane_editors.sync_editor_pane(buffer_state);
        true
    } else {
        false
    }
}
