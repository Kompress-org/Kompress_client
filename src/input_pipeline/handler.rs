// src/input_pipeline/handler.rs

use crate::state::app::state::AppState;
use crate::pages::{Router, Page};
use crate::modes::handlers::event::EventOutcome;
use crate::buffer::{BufferState, switch_buffer};
use crate::state::pages::auth::AuthState;
use crate::tui::terminal::core::TerminalCore;
use crate::services::grpc_client::GrpcClient;
use crate::services::auth::AuthClient;
use crate::pages::login;
use crate::pages::register;
use crate::pages::forms;
use anyhow::Result;

pub struct ActionContext<'a> {
    pub app_state: &'a mut AppState,
    pub router: &'a mut Router,
    pub buffer_state: &'a mut BufferState,
    pub auth_state: &'a mut AuthState,
    pub terminal: &'a mut TerminalCore,
    pub grpc_client: &'a mut GrpcClient,
    pub auth_client: &'a mut AuthClient,
}

pub trait LocalActionHandler {
    fn handle_action(&mut self, action: &str, app_state: &mut AppState) -> bool;
}

pub struct BindHandler;

impl BindHandler {
    pub async fn dispatch(action: &str, ctx: &mut ActionContext<'_>) -> Result<Option<EventOutcome>> {
        tracing::info!("BindHandler dispatching: '{}'", action);

        // 1. Global UI & Sidebar
        match action {
            "toggle_sidebar" => {
                ctx.app_state.ui.show_sidebar = !ctx.app_state.ui.show_sidebar;
                return Ok(Some(EventOutcome::Ok(format!("Sidebar {}", if ctx.app_state.ui.show_sidebar { "shown" } else { "hidden" }))));
            }
            "toggle_buffer_list" => {
                ctx.app_state.ui.show_buffer_list = !ctx.app_state.ui.show_buffer_list;
                return Ok(Some(EventOutcome::Ok(format!("Buffer list {}", if ctx.app_state.ui.show_buffer_list { "shown" } else { "hidden" }))));
            }
            "open_search" => {
                if let Page::Form(_) = &ctx.router.current {
                    if let Some(table_name) = ctx.app_state.current_view_table_name.clone() {
                        ctx.app_state.ui.show_search_palette = true;
                        ctx.app_state.search_state = Some(crate::search::state::SearchState::new(table_name));
                        return Ok(Some(EventOutcome::Ok("Search palette opened".to_string())));
                    }
                }
            }
            _ => {}
        }

        // 2. Buffer Management
        match action {
            "next_buffer" => {
                if switch_buffer(ctx.buffer_state, true) {
                    return Ok(Some(EventOutcome::Ok("Switched to next buffer".to_string())));
                }
            }
            "previous_buffer" => {
                if switch_buffer(ctx.buffer_state, false) {
                    return Ok(Some(EventOutcome::Ok("Switched to previous buffer".to_string())));
                }
            }
            "close_buffer" => {
                let current_table_name = ctx.app_state.current_view_table_name.as_deref();
                let message = ctx.buffer_state.close_buffer_with_intro_fallback(current_table_name);
                return Ok(Some(EventOutcome::Ok(message)));
            }
            _ => {}
        }

        // 3. Core Actions (Save / Quit / Revert)
        match action {
            "save" => {
                return Self::handle_save(ctx).await;
            }
            "force_quit" => {
                ctx.terminal.cleanup()?;
                return Ok(Some(EventOutcome::Exit("Force exiting.".to_string())));
            }
            "save_and_quit" => {
                let outcome = Self::handle_save(ctx).await?;
                ctx.terminal.cleanup()?;
                let msg = outcome.map(|o| o.get_message_if_ok()).unwrap_or_else(|| "Saved".to_string());
                return Ok(Some(EventOutcome::Exit(format!("{}. Exiting.", msg))));
            }
            "revert" => {
                return Self::handle_revert(ctx).await;
            }
            _ => {}
        }

        // 4. Page-Specific Fallback
        let handled = match &mut ctx.router.current {
            Page::Login(page) => page.handle_key_event_from_bind(action, ctx.app_state),
            Page::Register(page) => page.handle_key_event_from_bind(action, ctx.app_state),
            Page::AddLogic(page) => page.handle_key_event_from_bind(action, ctx.app_state),
            Page::AddTable(page) => page.handle_key_event_from_bind(action, ctx.app_state),
            _ => false,
        };

        if handled {
            Ok(Some(EventOutcome::Ok(String::new())))
        } else {
            Ok(None)
        }
    }

    async fn handle_save(ctx: &mut ActionContext<'_>) -> Result<Option<EventOutcome>> {
        match &mut ctx.router.current {
            Page::Login(state) => {
                let msg = login::logic::save(ctx.auth_state, state, ctx.auth_client, ctx.app_state).await?;
                Ok(Some(EventOutcome::Ok(msg)))
            }
            Page::Form(path) => {
                let outcome = forms::event::save_form(ctx.app_state, path, ctx.grpc_client).await?;
                Ok(Some(outcome))
            }
            _ => Ok(Some(EventOutcome::Ok("Nothing to save".to_string()))),
        }
    }

    async fn handle_revert(ctx: &mut ActionContext<'_>) -> Result<Option<EventOutcome>> {
        match &mut ctx.router.current {
            Page::Login(state) => {
                let msg = login::logic::revert(state, ctx.app_state).await;
                Ok(Some(EventOutcome::Ok(msg)))
            }
            Page::Register(state) => {
                let msg = crate::pages::register::revert(state, ctx.app_state).await;
                Ok(Some(EventOutcome::Ok(msg)))
            }
            Page::Form(path) => {
                let outcome = forms::event::revert_form(ctx.app_state, path, ctx.grpc_client).await?;
                Ok(Some(outcome))
            }
            _ => Ok(Some(EventOutcome::Ok("Nothing to revert".to_string()))),
        }
    }
}
