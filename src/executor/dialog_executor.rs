// src/executor/dialog_executor.rs

// TODO THIS IS PORTED src/modes/handlers/dialog_event.rs THAT IS BEING DEPRECATED
use crate::buffer::state::{AppView, BufferState};
use crate::executor::action::AppAction;
use crate::executor::logic::ActionExecutor;
use crate::navigation::Page;
use crate::ui::handlers::context::DialogPurpose::*;
use crate::{
    action_engine::orchestrator::logic::InputOrchestrator, dialog::DialogResult,
    navigation::Router, services::GrpcClient, state::app::state::AppState,
};

impl ActionExecutor {
    /// Tells everybody what to execute if certain button is hit in the dialog
    pub fn handle_dialog_result(
        result: DialogResult,
        state: &mut AppState,
        buffer: &mut BufferState,
        router: &mut Router,
    ) -> Option<AppAction> {
        let (purpose, index) = match result {
            DialogResult::Selected { purpose, index } => (purpose, index),
            DialogResult::Dismissed => return None,
        };

        match purpose {
            LoginSuccess => {
                if index == 0 {
                    state.ui.dialog.hide();
                    buffer.close_active_buffer();
                    buffer.update_history(AppView::Intro);
                    return Some(AppAction::Navigate(AppView::Intro));
                } else {
                    state.ui.dialog.hide();
                    state.interaction.command_message = "Login dialog closed".into();
                }
            }

            RegisterSuccess => {
                if index == 0 {
                    state.ui.dialog.hide();
                    buffer.close_active_buffer();
                    buffer.update_history(AppView::Login);
                    return Some(AppAction::Navigate(AppView::Login));
                }
            }

            ConfirmDeleteColumns => {
                if index == 0 {
                    if let Page::AddTable(ref mut p) = router.current {
                        let msg = crate::pages::admin_panel::add_table::logic::handle_delete_selected_columns(&mut p.state);
                        state.interaction.command_message = msg;
                    }
                } else {
                    state.ui.dialog.hide();
                    state.interaction.command_message = "Deletion cancelled.".to_string();
                }
            }

            SaveTableSuccess | SaveLogicSuccess => {
                if index == 0 {
                    state.ui.dialog.hide();
                    state.interaction.command_message = format!("{:?} dismissed.", purpose);
                    return Some(AppAction::Navigate(AppView::Admin));
                }
            }

            _ => {
                state.ui.dialog.hide();
                state.interaction.command_message = "Dialog closed.".into();
            }
        }

        None
    }
}
