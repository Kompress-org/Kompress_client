// src/modes/handlers/dialog_event.rs
/// WARNING DEPRECATED, KEEPING FOR THE REFERENCE UNTIL DIALOG IS BEING ASYNC AND SOLVED
use crate::pages;
use crate::{
    buffer::{state::BufferState, AppView},
    config::binds::config::Config,
    dialog::{self, DialogResult},
    modes::handlers::event::EventOutcome,
    navigation::{self, Page, Router},
    state::app::state::AppState,
};

use anyhow::Result;
use crossterm::event::Event;

/// Central dispatcher that interprets DialogResult produced by dialog::handle_dialog_input
pub async fn handle_dialog_result(
    event: &Event,
    config: &Config,
    app_state: &mut AppState,
    buffer_state: &mut BufferState,
    router: &mut Router,
) -> Result<EventOutcome> {
    if let Some(result) = dialog::handle_dialog_input(event, config, &mut app_state.ui.dialog) {
        match result {
            DialogResult::Dismissed => {
                return Ok(EventOutcome::Ok("Dialog dismissed".to_string()));
            }
            DialogResult::Selected { purpose, index } => {
                use crate::ui::handlers::context::DialogPurpose::*;

                match purpose {
                    LoginSuccess => {
                        if index == 0 {
                            if let Page::Login(state) = &mut router.current {
                                let message =
                                    pages::login::back_to_main(state, app_state, buffer_state)
                                        .await;
                                return Ok(EventOutcome::Ok(message));
                            }
                        } else {
                            app_state.ui.dialog.hide();
                            return Ok(EventOutcome::Ok("Login dialog closed".into()));
                        }
                    }
                    RegisterSuccess => {
                        if index == 0 {
                            if let Page::Register(state) = &mut router.current {
                                let message =
                                    pages::register::back_to_login(state, app_state, buffer_state)
                                        .await;
                                return Ok(EventOutcome::Ok(message));
                            }
                        }
                    }
                    ConfirmDeleteColumns => {
                        if index == 0 {
                            if let Page::AddTable2(page) = &mut router.current {
                                let msg = page
                                    .state
                                    .delete_selected_items()
                                    .unwrap_or_else(|| "No items selected for deletion".to_string());
                                return Ok(EventOutcome::Ok(msg));
                            }
                        } else {
                            app_state.ui.dialog.hide();
                            return Ok(EventOutcome::Ok("Deletion cancelled.".to_string()));
                        }
                    }
                    SaveTableSuccess => {
                        if index == 0 {
                            app_state.ui.dialog.hide();
                            buffer_state.update_history(AppView::Admin);
                            return Ok(EventOutcome::Ok(
                                "SaveTable success dialog dismissed.".into(),
                            ));
                        }
                    }
                    SaveLogicSuccess => {
                        if index == 0 {
                            app_state.ui.dialog.hide();
                            buffer_state.update_history(AppView::Admin);
                            return Ok(EventOutcome::Ok(
                                "SaveLogic success dialog dismissed.".into(),
                            ));
                        }
                    }
                    _ => {
                        app_state.ui.dialog.hide();
                        return Ok(EventOutcome::Ok(
                            "Dialog closed with unknown purpose.".into(),
                        ));
                    }
                }
            }
        }
    }

    Ok(EventOutcome::Ok(String::new()))
}
